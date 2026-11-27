//! frpc process lifecycle for the active profile.

use std::path::PathBuf;
use std::sync::Arc;

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::Mutex;

use crate::loghub::LogHub;
use crate::store::now_rfc3339;
use crate::toml::write_toml;
use crate::types::{Profile, STATUS_ERROR, STATUS_RUNNING, STATUS_STOPPED, STATUS_STOPPING};

struct Inner {
    child: Option<Child>,
    status: String,
    pid: i32,
    started_at: String,
    profile_id: String,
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
                status: STATUS_STOPPED.to_string(),
                pid: 0,
                started_at: String::new(),
                profile_id: String::new(),
            }),
            logs,
        }
    }

    pub async fn status(&self) -> String {
        self.inner.lock().await.status.clone()
    }

    pub async fn pid(&self) -> i32 {
        self.inner.lock().await.pid
    }

    pub async fn started_at(&self) -> String {
        self.inner.lock().await.started_at.clone()
    }

    pub async fn active_profile_id(&self) -> String {
        self.inner.lock().await.profile_id.clone()
    }

    /// Spawns frpc for `profile`. The caller must have already ensured the
    /// binary exists.
    pub async fn start(
        &self,
        profile: &Profile,
        store_dir: &std::path::Path,
        frpc_path: &std::path::Path,
    ) -> Result<(), String> {
        self.stop().await.ok();

        let config_path: PathBuf = write_toml(profile, &store_dir.join("toml"))
            .map_err(|e| format!("写入配置失败: {}", e))?
            .into();

        let mut command = Command::new(frpc_path);
        command
            .arg("-c")
            .arg(&config_path)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .stdin(std::process::Stdio::null());
        #[cfg(windows)]
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW

        let mut child = command
            .spawn()
            .map_err(|e| format!("启动 frpc 失败: {}", e))?;

        let pid = child.id().unwrap_or(0) as i32;

        if let Some(stdout) = child.stdout.take() {
            spawn_reader(stdout, self.logs.clone());
        }
        if let Some(stderr) = child.stderr.take() {
            spawn_reader(stderr, self.logs.clone());
        }

        {
            let mut inner = self.inner.lock().await;
            inner.child = Some(child);
            inner.status = STATUS_RUNNING.to_string();
            inner.pid = pid;
            inner.started_at = now_rfc3339();
            inner.profile_id = profile.id.clone();
        }
        Ok(())
    }

    pub async fn stop(&self) -> Result<(), String> {
        let mut inner = self.inner.lock().await;
        let Some(mut child) = inner.child.take() else {
            inner.status = STATUS_STOPPED.to_string();
            inner.pid = 0;
            return Ok(());
        };
        inner.status = STATUS_STOPPING.to_string();
        let _ = child.start_kill();
        let _ = tokio::time::timeout(std::time::Duration::from_secs(5), child.wait()).await;
        inner.status = STATUS_STOPPED.to_string();
        inner.pid = 0;
        inner.started_at.clear();
        Ok(())
    }

    /// Detects that frpc exited on its own (for example when the server is
    /// unreachable and `loginFailExit` is enabled). Returns true on the
    /// transition from running to stopped so the caller can refresh the UI.
    pub async fn check_exit(&self) -> bool {
        let mut inner = self.inner.lock().await;
        let exited = match inner.child.as_mut() {
            Some(child) => match child.try_wait() {
                Ok(Some(status)) => Some(status.success()),
                Ok(None) => None,
                Err(_) => Some(false),
            },
            None => None,
        };

        let Some(success) = exited else {
            return false;
        };
        inner.child = None;
        inner.pid = 0;
        inner.started_at.clear();
        inner.status = if success {
            STATUS_STOPPED.to_string()
        } else {
            STATUS_ERROR.to_string()
        };
        true
    }

}

fn spawn_reader<R>(reader: R, logs: Arc<LogHub>)
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut lines = BufReader::new(reader).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            logs.add(&line);
        }
    });
}
