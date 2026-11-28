//! frpc process lifecycle for the active profile.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

#[cfg(windows)]
use std::os::windows::io::OwnedHandle;

use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::Mutex;

use crate::loghub::{LogHub, LogSource};
use crate::store::now_rfc3339;
use crate::toml::write_toml;
use crate::types::{Profile, STATUS_ERROR, STATUS_RUNNING, STATUS_STOPPED};

const STOP_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_OUTPUT_LINE_BYTES: usize = 16 * 1024;

#[derive(Clone)]
pub struct RunnerSnapshot {
    pub status: String,
    pub pid: i32,
    pub started_at: String,
    pub has_child: bool,
}

impl RunnerSnapshot {
    fn idle(status: &str) -> Self {
        Self {
            status: status.into(),
            pid: 0,
            started_at: String::new(),
            has_child: false,
        }
    }
}

/// A confirmed exit that the UI should report, including the frpc output that
/// explains why the process stopped.
pub struct ProcessExit {
    pub status: String,
    pub message: String,
}

struct Inner {
    child: Option<Child>,
    #[cfg(windows)]
    job: Option<OwnedHandle>,
    snapshot: RunnerSnapshot,
    exit_check_failed: bool,
    source: LogSource,
    started_log_id: i64,
}

impl Inner {
    fn clear_child(&mut self, status: &str) {
        self.child = None;
        #[cfg(windows)]
        {
            self.job = None;
        }
        self.snapshot = RunnerSnapshot::idle(status);
        self.exit_check_failed = false;
        self.source = LogSource::default();
        self.started_log_id = 0;
    }
}

pub struct Runner {
    inner: Mutex<Inner>,
    logs: Arc<LogHub>,
}

impl Runner {
    pub fn new(logs: Arc<LogHub>) -> Self {
        Self {
            inner: Mutex::new(Inner {
                child: None,
                #[cfg(windows)]
                job: None,
                snapshot: RunnerSnapshot::idle(STATUS_STOPPED),
                exit_check_failed: false,
                source: LogSource::default(),
                started_log_id: 0,
            }),
            logs,
        }
    }

    pub async fn snapshot(&self) -> RunnerSnapshot {
        self.inner.lock().await.snapshot.clone()
    }

    /// Spawns frpc for the profile when no previous process is running.
    pub async fn start(
        &self,
        profile: &Profile,
        store_dir: &Path,
        frpc_path: &Path,
    ) -> Result<(), String> {
        let mut inner = self.inner.lock().await;
        self.poll_exit(&mut inner)?;
        if inner.child.is_some() {
            return Err("frpc 已在运行，请先停止再启动".into());
        }

        let config_path = write_toml(profile, &store_dir.join("toml")).map_err(|error| {
            inner.snapshot.status = STATUS_ERROR.into();
            format!("写入 frpc 配置失败：{error}")
        })?;

        let mut command = Command::new(frpc_path);
        command
            .arg("-c")
            .arg(&config_path)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .stdin(std::process::Stdio::null())
            .kill_on_drop(true);
        #[cfg(windows)]
        let job = {
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
            windows_job::create().map_err(|error| {
                inner.snapshot.status = STATUS_ERROR.into();
                format!("无法创建 frpc 进程组：{error}")
            })?
        };

        let mut child = command.spawn().map_err(|error| {
            inner.snapshot.status = STATUS_ERROR.into();
            format!("启动 frpc 失败：{error}")
        })?;
        let pid = child.id().unwrap_or(0) as i32;
        let snapshot = RunnerSnapshot {
            status: STATUS_RUNNING.into(),
            pid,
            started_at: now_rfc3339(),
            has_child: true,
        };
        let token: Arc<str> = profile.token.as_str().into();
        let source = LogSource::for_profile(profile);
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        #[cfg(windows)]
        if let Err(error) = windows_job::attach(&job, &child) {
            if let Some(stdout) = stdout {
                spawn_reader(
                    stdout,
                    self.logs.clone(),
                    token.clone(),
                    false,
                    source.clone(),
                );
            }
            if let Some(stderr) = stderr {
                spawn_reader(stderr, self.logs.clone(), token, true, source.clone());
            }
            let message = format!("无法管理 frpc 进程组（PID {pid}）：{error}");
            inner.clear_child(STATUS_ERROR);
            return match terminate_child(&mut child, pid).await {
                Ok(()) => Err(message),
                Err(cleanup) => {
                    inner.child = Some(child);
                    inner.snapshot = snapshot;
                    inner.source = source;
                    Err(format!("{message}。{cleanup}"))
                }
            };
        }

        inner.child = Some(child);
        #[cfg(windows)]
        {
            inner.job = Some(job);
        }
        inner.snapshot = snapshot;
        inner.source = source.clone();
        inner.started_log_id = self.logs.last_id();
        self.logs.add_profile_line(
            "info",
            &format!("frpc 进程已启动（PID {pid}）"),
            &source,
        );
        if let Some(stdout) = stdout {
            spawn_reader(
                stdout,
                self.logs.clone(),
                token.clone(),
                false,
                source.clone(),
            );
        }
        if let Some(stderr) = stderr {
            spawn_reader(stderr, self.logs.clone(), token, true, source);
        }
        Ok(())
    }

    pub async fn stop(&self) -> Result<(), String> {
        let mut inner = self.inner.lock().await;
        let pid = inner.snapshot.pid;
        let Some(child) = inner.child.as_mut() else {
            inner.clear_child(STATUS_STOPPED);
            return Ok(());
        };

        // Keep ownership if the wait fails or is cancelled. The monitor can
        // still observe the process, and another start cannot replace it.
        terminate_child(child, pid).await?;
        let source = inner.source.clone();
        inner.clear_child(STATUS_STOPPED);
        self.logs.add_profile_line(
            "info",
            &format!("frpc 进程已停止（PID {pid}）"),
            &source,
        );
        Ok(())
    }

    /// Returns the confirmed spontaneous exit once, with the reason frpc printed.
    pub async fn check_exit(&self) -> Option<ProcessExit> {
        let mut inner = self.inner.lock().await;
        self.poll_exit(&mut inner).unwrap_or(None)
    }

    fn poll_exit(&self, inner: &mut Inner) -> Result<Option<ProcessExit>, String> {
        let Some(child) = inner.child.as_mut() else {
            return Ok(None);
        };
        let pid = inner.snapshot.pid;
        let status = match child.try_wait() {
            Ok(Some(status)) => status,
            Ok(None) => {
                inner.exit_check_failed = false;
                return Ok(None);
            }
            Err(error) => {
                let message = format!("无法查询 frpc 进程状态（PID {pid}）：{error}");
                if !inner.exit_check_failed {
                    self.logs.add_profile_line("error", &message, &inner.source);
                    inner.exit_check_failed = true;
                }
                return Err(message);
            }
        };

        let (state, level, label) = if status.success() {
            (STATUS_STOPPED, "warning", "frpc 进程已自行退出")
        } else {
            (STATUS_ERROR, "error", "frpc 启动失败或异常退出")
        };
        let source = inner.source.clone();
        // frpc 0.5x prints its fatal reason without a level marker, so the last
        // output line is the most useful explanation for the exit.
        let reason = self
            .logs
            .last_frpc_line(
                &source.profile_id,
                &source.profile_name,
                inner.started_log_id,
            )
            .map(|line| truncate(line.trim(), 300))
            .filter(|line| !line.is_empty());
        let message = match reason {
            Some(reason) => format!("{label}（PID {pid}，{status}）：{reason}"),
            None => format!("{label}（PID {pid}，{status}）"),
        };
        inner.clear_child(state);
        self.logs.add_profile_line(level, &message, &source);
        Ok(Some(ProcessExit {
            status: state.into(),
            message,
        }))
    }
}

fn truncate(line: &str, max_bytes: usize) -> String {
    if line.len() <= max_bytes {
        return line.to_string();
    }
    let mut end = max_bytes;
    while !line.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &line[..end])
}

async fn terminate_child(child: &mut Child, pid: i32) -> Result<(), String> {
    if let Err(error) = child.start_kill() {
        // The process can exit independently before the stop request.
        return match child.try_wait() {
            Ok(Some(_)) => Ok(()),
            _ => Err(format!("无法终止 frpc 进程（PID {pid}）：{error}")),
        };
    }

    match tokio::time::timeout(STOP_TIMEOUT, child.wait()).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(error)) => Err(format!("无法确认 frpc 进程已退出（PID {pid}）：{error}")),
        Err(_) => Err(format!("等待 frpc 进程退出超时（PID {pid}）")),
    }
}

#[cfg(windows)]
mod windows_job {
    use std::io;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::ptr;

    use tokio::process::Child;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    pub fn create() -> io::Result<OwnedHandle> {
        // A nameless, non-inheritable job dies with the application's last handle.
        // SAFETY: Null pointers request default security attributes and no name.
        let handle = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: A successful CreateJobObjectW call transfers ownership of this handle.
        let job = unsafe { OwnedHandle::from_raw_handle(handle) };
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: The handle and fully initialized information structure both live
        // for the duration of the call, with the corresponding information class.
        let configured = unsafe {
            SetInformationJobObject(
                job.as_raw_handle(),
                JobObjectExtendedLimitInformation,
                ptr::from_ref(&limits).cast(),
                std::mem::size_of_val(&limits) as u32,
            )
        };
        if configured == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(job)
    }

    pub fn attach(job: &OwnedHandle, child: &Child) -> io::Result<()> {
        let process = child
            .raw_handle()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "frpc 进程已退出"))?;
        // SAFETY: The owned job and borrowed child both keep their handles alive.
        if unsafe { AssignProcessToJobObject(job.as_raw_handle(), process) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

fn spawn_reader<R>(
    reader: R,
    logs: Arc<LogHub>,
    token: Arc<str>,
    is_stderr: bool,
    source: LogSource,
) where
    R: AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        read_output(reader, &logs, &token, is_stderr, &source).await;
    });
}

async fn read_output<R: AsyncRead + Unpin>(
    reader: R,
    logs: &LogHub,
    token: &str,
    is_stderr: bool,
    source: &LogSource,
) {
    let stream = if is_stderr { "stderr" } else { "stdout" };
    let mut reader = BufReader::new(reader);
    let mut line = Vec::new();
    let mut oversized = false;

    loop {
        let bytes = match reader.fill_buf().await {
            Ok(bytes) => bytes,
            Err(error) => {
                logs.add_profile_line(
                    "error",
                    &format!("读取 frpc {stream} 失败：{error}"),
                    source,
                );
                break;
            }
        };
        let line_end = bytes.iter().position(|&byte| byte == b'\n');
        let content_len = line_end.unwrap_or(bytes.len());
        let end_of_stream = bytes.is_empty();
        if !oversized {
            if content_len <= MAX_OUTPUT_LINE_BYTES - line.len() {
                line.extend_from_slice(&bytes[..content_len]);
            } else {
                oversized = true;
            }
        }
        reader.consume(content_len + usize::from(line_end.is_some()));

        if line_end.is_some() || end_of_stream {
            if oversized {
                logs.add_profile_line(
                    "warning",
                    &format!("frpc {stream} 的一条输出超过 16 KiB，已省略"),
                    source,
                );
            } else if !line.is_empty() {
                logs.add_frpc_line(
                    &String::from_utf8_lossy(&line),
                    token,
                    is_stderr,
                    source,
                );
            }
            line.clear();
            oversized = false;
        }
        if end_of_stream {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[tokio::test]
    async fn windows_job_closes_its_child() {
        let job = windows_job::create().unwrap();
        let mut child = Command::new("cmd.exe")
            .args(["/d", "/q", "/c", "set /p waiting="])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        // Keep the input pipe open so the fixture waits until the job closes.
        let _stdin = child.stdin.take().unwrap();
        windows_job::attach(&job, &child).unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(child.try_wait().unwrap().is_none());

        drop(job);
        let _ = tokio::time::timeout(STOP_TIMEOUT, child.wait())
            .await
            .expect("closing the job should terminate its child")
            .expect("wait for child");
    }

    #[tokio::test]
    async fn pipe_keeps_reading_after_invalid_utf8_and_oversized_line() {
        let logs = LogHub::new(10);
        let mut output = b"first\r\nbad \xff encoding\n".to_vec();
        output.extend(std::iter::repeat(b'x').take(MAX_OUTPUT_LINE_BYTES + 1));
        output.extend_from_slice(b"\nlast");
        read_output(
            output.as_slice(),
            &logs,
            "",
            false,
            &LogSource::default(),
        )
        .await;

        let entries = logs.history();
        assert_eq!(entries.len(), 4);
        assert_eq!(entries[0].message, "first");
        assert_eq!(entries[1].message, "bad \u{fffd} encoding");
        assert_eq!(entries[2].level, "warning");
        assert!(entries[2].message.contains("超过 16 KiB"));
        assert_eq!(entries[3].message, "last");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn concurrent_starts_keep_a_single_owned_process() {
        let dir = TestDirectory::new();
        let profile = Profile {
            id: "profile_1".into(),
            ..Default::default()
        };
        let binary = dir.script("exec sleep 60");
        let logs = Arc::new(LogHub::new(10));
        let runner = Runner::new(logs.clone());

        let (first, second) = tokio::join!(
            runner.start(&profile, &dir.0, &binary),
            runner.start(&profile, &dir.0, &binary),
        );
        assert_ne!(first.is_ok(), second.is_ok());
        let running = runner.snapshot().await;
        assert!(running.has_child);
        assert_eq!(running.status, STATUS_RUNNING);
        assert!(running.pid > 0);
        assert_eq!(logs.history().len(), 1);

        runner.stop().await.unwrap();
        let stopped = runner.snapshot().await;
        assert!(!stopped.has_child);
        assert_eq!(stopped.status, STATUS_STOPPED);
        assert_eq!(stopped.pid, 0);
        assert!(stopped.started_at.is_empty());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn monitor_reaps_failed_process_and_reports_exit_once() {
        let dir = TestDirectory::new();
        let profile = Profile {
            id: "profile_1".into(),
            ..Default::default()
        };
        let binary = dir.script("echo \"login failed\" >&2\nexit 7");
        let logs = Arc::new(LogHub::new(10));
        let runner = Runner::new(logs.clone());
        runner.start(&profile, &dir.0, &binary).await.unwrap();

        // Let the output reader store frpc's last line before the monitor
        // collects the exit reason, as it does on a real failure.
        tokio::time::timeout(Duration::from_secs(2), async {
            while logs.history().len() < 2 {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
        let exit = tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                if let Some(exit) = runner.check_exit().await {
                    break exit;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
        assert_eq!(exit.status, STATUS_ERROR);
        assert!(exit.message.contains("exit status: 7"));
        assert!(exit.message.contains("login failed"));

        let failed = runner.snapshot().await;
        assert!(!failed.has_child);
        assert_eq!(failed.status, STATUS_ERROR);
        assert_eq!(failed.pid, 0);
        assert!(runner.check_exit().await.is_none());
        let entries = logs.history();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[2].level, "error");
        assert!(entries[2].message.contains("login failed"));
        assert!(entries[2].message.contains("exit status: 7"));
    }

    #[cfg(unix)]
    struct TestDirectory(std::path::PathBuf);

    #[cfg(unix)]
    impl TestDirectory {
        fn new() -> Self {
            let dir = std::env::temp_dir()
                .join(format!("yuanyuan-runner-{:016x}", rand::random::<u64>()));
            std::fs::create_dir(&dir).unwrap();
            Self(dir)
        }

        fn script(&self, body: &str) -> std::path::PathBuf {
            use std::os::unix::fs::PermissionsExt;

            let file = self.0.join("frpc");
            std::fs::write(&file, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o700)).unwrap();
            file
        }
    }

    #[cfg(unix)]
    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}
