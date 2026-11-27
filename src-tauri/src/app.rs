//! Application state shared by all Tauri commands.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tauri::{AppHandle, Emitter};
use tokio::sync::Mutex;

use crate::autostart;
use crate::loghub::LogHub;
use crate::runner::Runner;
use crate::store::Store;
use crate::types::{
    AppState, DownloadProgress, Profile, RuntimeInfo, Settings, ValidationIssue, STATUS_RUNNING,
};
use crate::update::Updater;
use crate::validation::validate_profile;

pub struct App {
    pub store: Mutex<Store>,
    pub runner: Arc<Runner>,
    pub updater: Mutex<Updater>,
    pub logs: Arc<LogHub>,
    pub runtime: Mutex<RuntimeInfo>,
    installing: AtomicBool,
    /// A reconnect is already scheduled; prevents stacking retries.
    reconnecting: AtomicBool,
    /// The user pressed Stop, so an unexpected-exit reconnect must not fire.
    user_stopped: AtomicBool,
}

impl App {
    pub fn new(config_dir: PathBuf, app_dir: PathBuf) -> Self {
        let store = Store::load(config_dir);
        let logs = Arc::new(LogHub::new(1000));
        let runner = Arc::new(Runner::new(logs.clone()));
        let mut updater = Updater::new(&app_dir);
        updater.set_source(&store.settings().frpc_source);

        Self {
            store: Mutex::new(store),
            runner,
            updater: Mutex::new(updater),
            logs,
            runtime: Mutex::new(RuntimeInfo::default()),
            installing: AtomicBool::new(false),
            reconnecting: AtomicBool::new(false),
            user_stopped: AtomicBool::new(false),
        }
    }

    pub async fn snapshot(&self) -> AppState {
        let (profiles, active_profile_id, settings) = {
            let store = self.store.lock().await;
            (
                store.profiles().to_vec(),
                store.active_profile_id().to_string(),
                store.settings().clone(),
            )
        };
        let status = self.runner.status().await;
        let runtime = self.runtime.lock().await.clone();
        AppState {
            profiles,
            active_profile_id,
            running: status == STATUS_RUNNING,
            status,
            settings,
            runtime,
        }
    }

    pub async fn emit_state(&self, app: &AppHandle) {
        let state = self.snapshot().await;
        let _ = app.emit("state:changed", state);
    }

    /// Returns a callback that streams download progress to the frontend.
    pub fn progress_emitter(app: AppHandle) -> impl Fn(DownloadProgress) + Send + Sync {
        move |progress| {
            let _ = app.emit("update:progress", progress);
        }
    }

    pub async fn refresh_runtime(&self) {
        let mut updater = self.updater.lock().await;
        let mut info = updater.current_info().await;
        info.pid = self.runner.pid().await;
        info.started_at = self.runner.started_at().await;
        *self.runtime.lock().await = info;
    }

    pub async fn apply_autostart(&self, settings: &Settings) -> Result<(), String> {
        let exe = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .to_string();
        if settings.auto_start {
            autostart::enable(&exe, settings.start_minimized)
        } else {
            autostart::disable()
        }
    }

    pub async fn validate(&self, profile: &Profile) -> Vec<ValidationIssue> {
        let store = self.store.lock().await;
        validate_profile(profile, store.profiles(), &profile.id)
    }

    pub async fn start_active(&self) -> Result<(), String> {
        let (profile, store_dir) = {
            let store = self.store.lock().await;
            let profile = store
                .active_profile()
                .ok_or_else(|| "请先选择一个配置".to_string())?;
            let issues = validate_profile(&profile, store.profiles(), &profile.id);
            if let Some(first) = issues.first() {
                return Err(first.message.clone());
            }
            (profile, store.dir().to_path_buf())
        };

        let frpc_path = {
            let updater = self.updater.lock().await;
            if !updater.is_installed() {
                return Err("frpc 未安装，请先点「立即安装」下载".into());
            }
            // Fail early with a readable reason instead of a silent exit.
            updater.verify_binary().await?;
            updater.binary_path()
        };

        self.user_stopped.store(false, Ordering::SeqCst);
        self.runner.start(&profile, &store_dir, &frpc_path).await?;
        self.refresh_runtime().await;
        Ok(())
    }

    /// Records that the stop was intentional, so no reconnect is scheduled.
    pub fn mark_user_stopped(&self) {
        self.user_stopped.store(true, Ordering::SeqCst);
        self.reconnecting.store(false, Ordering::SeqCst);
    }

    /// Schedules a single reconnect attempt 5 seconds after frpc exits on its
    /// own. Skipped when the user stopped it manually or disabled the option.
    pub fn spawn_auto_reconnect(self: &Arc<Self>, app: AppHandle) {
        if self.user_stopped.load(Ordering::SeqCst) {
            return;
        }
        if self.reconnecting.swap(true, Ordering::SeqCst) {
            return;
        }

        let this = self.clone();
        tauri::async_runtime::spawn(async move {
            this.logs
                .add("[自动重连] frpc 连接中断，5 秒后自动重试…");
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;

            let enabled = {
                let store = this.store.lock().await;
                store.settings().auto_reconnect
            };
            let idle = this.runner.status().await != STATUS_RUNNING;
            let cancelled = this.user_stopped.load(Ordering::SeqCst);

            if enabled && idle && !cancelled {
                match this.start_active().await {
                    Ok(()) => this.logs.add("[自动重连] 已重启 frpc，正在连接服务器…"),
                    Err(err) => this.logs.add(&format!("[自动重连] 启动失败: {}", err)),
                }
                this.emit_state(&app).await;
            }

            this.reconnecting.store(false, Ordering::SeqCst);
        });
    }

    pub async fn restart_active(&self) -> Result<(), String> {
        self.runner.stop().await.ok();
        self.start_active().await
    }

    /// Downloads frpc in the background. Returns immediately; progress and the
    /// final state arrive through events.
    pub fn spawn_install(self: &Arc<Self>, app: AppHandle) -> Result<(), String> {
        if self.installing.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        let this = self.clone();
        tauri::async_runtime::spawn(async move {
            let emit = App::progress_emitter(app.clone());
            let result = {
                let updater = this.updater.lock().await;
                updater.install_latest(emit).await
            };
            if let Err(err) = &result {
                let _ = app.emit(
                    "update:progress",
                    DownloadProgress {
                        active: false,
                        stage: "error".into(),
                        error: err.clone(),
                        ..Default::default()
                    },
                );
            }
            this.installing.store(false, Ordering::SeqCst);
            this.refresh_runtime().await;
            this.emit_state(&app).await;
            // Keep the error visible in the log panel as well.
            if let Err(err) = result {
                this.logs.add(&format!("frpc 安装失败: {}", err));
            }
        });
        Ok(())
    }
}
