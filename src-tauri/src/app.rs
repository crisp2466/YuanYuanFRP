//! Application state shared by all Tauri commands.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Emitter};
use tokio::sync::{oneshot, Mutex};

use crate::autostart;
use crate::loghub::LogHub;
use crate::runner::Runner;
use crate::store::{validate_settings, Store};
use crate::types::{AppState, DownloadProgress, Profile, RuntimeInfo, Settings, ValidationIssue};
use crate::update::Updater;
use crate::validation::validate_profile;

pub(crate) struct Operations {
    // A manual action invalidates delayed reconnects and startup auto-connect.
    generation: u64,
    reconnect: bool,
    install_cancel: Option<oneshot::Sender<()>>,
    closing: bool,
}

pub struct App {
    pub(crate) operations: Mutex<Operations>,
    pub store: Mutex<Store>,
    pub runner: Runner,
    pub logs: Arc<LogHub>,
    updater: Mutex<Updater>,
    runtime: Mutex<RuntimeInfo>,
}

impl App {
    pub fn new(config_dir: PathBuf, app_dir: &Path) -> Self {
        let mut store = Store::load(config_dir);
        let logs = Arc::new(LogHub::new(1000));
        for warning in store.take_load_warnings() {
            logs.add_with_level("warning", &warning);
        }
        let runner = Runner::new(logs.clone());
        let updater = Updater::new(app_dir);

        Self {
            operations: Mutex::new(Operations {
                generation: 0,
                reconnect: false,
                install_cancel: None,
                closing: false,
            }),
            store: Mutex::new(store),
            runner,
            logs,
            updater: Mutex::new(updater),
            runtime: Mutex::new(RuntimeInfo::default()),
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
        let process = self.runner.snapshot().await;
        let mut runtime = self.runtime.lock().await.clone();
        runtime.pid = process.pid;
        runtime.started_at = process.started_at;
        AppState {
            profiles,
            active_profile_id,
            running: process.has_child,
            status: process.status,
            settings,
            runtime,
        }
    }

    pub async fn emit_state(&self, app: &AppHandle) {
        let state = self.snapshot().await;
        let _ = app.emit("state:changed", state);
    }

    pub async fn validate(&self, profile: &Profile) -> Vec<ValidationIssue> {
        let store = self.store.lock().await;
        validate_profile(profile, store.profiles(), &profile.id)
    }

    pub async fn change_settings(&self, app: &AppHandle, settings: Settings) -> Result<(), String> {
        validate_settings(&settings)?;
        let _operation = self.operations.lock().await;
        let mut store = self.store.lock().await;
        let previous = store.settings().clone();
        let changed = previous.auto_start != settings.auto_start
            || (settings.auto_start && previous.start_minimized != settings.start_minimized);

        if changed {
            Self::apply_autostart(&settings).inspect_err(|err| {
                self.logs
                    .add_with_level("error", &format!("更新开机启动设置失败：{err}"));
            })?;
        }
        if let Err(err) = store.update_settings(settings) {
            if changed {
                if let Err(rollback) = Self::apply_autostart(&previous) {
                    self.logs
                        .add_with_level("error", &format!("恢复开机启动设置失败：{rollback}"));
                }
            }
            self.logs
                .add_with_level("error", &format!("保存应用设置失败：{err}"));
            return Err(err);
        }
        drop(store);
        self.emit_state(app).await;
        Ok(())
    }

    fn apply_autostart(settings: &Settings) -> Result<(), String> {
        if settings.auto_start {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            autostart::enable(&exe.to_string_lossy(), settings.start_minimized)
        } else {
            autostart::disable()
        }
    }

    async fn prepare_profile(
        &self,
        id: Option<&str>,
    ) -> Result<(Profile, PathBuf, PathBuf), String> {
        let (profile, store_dir) = {
            let store = self.store.lock().await;
            let profile = match id {
                Some(id) => store.find_profile(id).cloned(),
                None => store.active_profile(),
            }
            .ok_or_else(|| "请先选择一个配置".to_string())?;

            if let Some(issue) = validate_profile(&profile, store.profiles(), &profile.id).first() {
                return Err(issue.message.clone());
            }
            (profile, store.dir().to_path_buf())
        };

        let updater = self.updater.lock().await;
        let version = updater.verify_binary().await;
        let info = updater.info_for_version(version.as_deref().unwrap_or_default());
        *self.runtime.lock().await = info;
        version?;

        Ok((profile, store_dir, updater.binary_path()))
    }

    async fn start_active(&self, operation: &mut Operations, restart: bool) -> Result<(), String> {
        if operation.closing {
            return Err("应用正在退出".into());
        }
        if operation.install_cancel.is_some() {
            return Err("请等待 frpc 安装完成后再启动".into());
        }
        if !restart {
            self.runner.check_exit().await;
            if self.runner.snapshot().await.has_child {
                return Ok(());
            }
        }

        let (profile, store_dir, frpc_path) = self.prepare_profile(None).await?;
        if restart {
            self.runner.stop().await?;
        }
        self.runner.start(&profile, &store_dir, &frpc_path).await?;
        operation.reconnect = true;
        Ok(())
    }

    pub async fn start(&self, app: &AppHandle, restart: bool) -> Result<(), String> {
        let mut operation = self.operations.lock().await;
        if operation.install_cancel.is_none() && !operation.closing {
            operation.generation += 1;
        }
        let result = self.start_active(&mut operation, restart).await;
        if let Err(err) = &result {
            let action = if restart { "重启" } else { "启动" };
            self.logs
                .add_with_level("error", &format!("frpc {action}失败：{err}"));
        }
        self.emit_state(app).await;
        result
    }

    pub async fn stop(&self, app: &AppHandle) -> Result<(), String> {
        let mut operation = self.operations.lock().await;
        operation.generation += 1;
        operation.reconnect = false;
        let result = self.runner.stop().await;
        if let Err(err) = &result {
            self.logs
                .add_with_level("error", &format!("停止 frpc 失败：{err}"));
        }
        self.emit_state(app).await;
        result
    }

    pub async fn activate(&self, app: &AppHandle, id: &str) -> Result<(), String> {
        let mut operation = self.operations.lock().await;
        let previous = self.store.lock().await.active_profile_id().to_string();
        if id == previous {
            return Ok(());
        }

        let result = self.switch_profile(&previous, id).await;
        match &result {
            Ok(()) => operation.generation += 1,
            Err(err) => self
                .logs
                .add_with_level("error", &format!("切换配置失败：{err}")),
        }
        self.emit_state(app).await;
        result
    }

    async fn switch_profile(&self, previous: &str, id: &str) -> Result<(), String> {
        if !self.runner.snapshot().await.has_child {
            return self.store.lock().await.set_active_profile(id);
        }
        if id.is_empty() {
            return Err("请先停止运行，再取消当前配置".into());
        }

        let (target, store_dir, frpc_path) = self.prepare_profile(Some(id)).await?;
        self.runner.stop().await?;
        let result = async {
            self.store.lock().await.set_active_profile(id)?;
            self.runner.start(&target, &store_dir, &frpc_path).await
        }
        .await;

        if result.is_err() {
            let (rollback, previous_profile) = {
                let mut store = self.store.lock().await;
                let rollback = if store.active_profile_id() == previous {
                    Ok(())
                } else {
                    store.set_active_profile(previous)
                };
                (rollback, store.find_profile(previous).cloned())
            };
            if let Err(err) = rollback {
                self.logs
                    .add_with_level("error", &format!("恢复原配置选择失败：{err}"));
            } else if !self.runner.snapshot().await.has_child {
                if let Some(profile) = previous_profile {
                    match self.runner.start(&profile, &store_dir, &frpc_path).await {
                        Ok(()) => self.logs.add_with_level("info", "已恢复原配置的 frpc 进程"),
                        Err(err) => self
                            .logs
                            .add_with_level("error", &format!("重新启动原配置失败：{err}")),
                    }
                }
            }
        }
        result
    }

    pub async fn monitor_exit(self: &Arc<Self>, app: &AppHandle) {
        let operation = self.operations.lock().await;
        if !self.runner.check_exit().await {
            return;
        }
        self.emit_state(app).await;
        if operation.closing
            || !operation.reconnect
            || !self.store.lock().await.settings().auto_reconnect
        {
            return;
        }

        let generation = operation.generation;
        self.logs
            .add_with_level("warning", "frpc 意外退出，5 秒后自动重连");
        let state = self.clone();
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_secs(5)).await;
            let mut operation = state.operations.lock().await;
            if operation.generation != generation
                || operation.closing
                || !state.store.lock().await.settings().auto_reconnect
            {
                return;
            }
            let result = state.start_active(&mut operation, false).await;
            if let Err(err) = result {
                state
                    .logs
                    .add_with_level("error", &format!("自动重连失败：{err}"));
            }
            state.emit_state(&app).await;
        });
    }

    pub async fn check_for_update(&self, app: &AppHandle) -> Result<RuntimeInfo, String> {
        if self.operations.lock().await.install_cancel.is_some() {
            return Err("frpc 安装正在进行".into());
        }
        let latest = Updater::latest_version().await.inspect_err(|err| {
            self.logs
                .add_with_level("warning", &format!("检查 frpc 更新失败：{err}"));
        })?;

        let operation = self.operations.lock().await;
        if operation.closing || operation.install_cancel.is_some() {
            return Ok(self.snapshot().await.runtime);
        }
        let mut updater = self.updater.lock().await;
        updater.set_latest_version(latest);
        *self.runtime.lock().await = updater.installed_info().await;
        self.emit_state(app).await;
        Ok(self.snapshot().await.runtime)
    }

    pub async fn install(self: &Arc<Self>, app: &AppHandle) -> Result<(), String> {
        let mut operation = self.operations.lock().await;
        if operation.install_cancel.is_some() {
            return Ok(());
        }
        if operation.closing {
            return Err("应用正在退出".into());
        }
        if self.runner.snapshot().await.has_child {
            return Err("请先停止 frpc 再更新".into());
        }

        operation.generation += 1;
        let (cancel, cancelled) = oneshot::channel();
        operation.install_cancel = Some(cancel);
        let source = self.store.lock().await.settings().frpc_source.clone();
        let state = self.clone();
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            state.run_install(&app, &source, cancelled).await;
        });
        Ok(())
    }

    async fn run_install(
        &self,
        app: &AppHandle,
        source: &str,
        cancelled: oneshot::Receiver<()>,
    ) -> bool {
        self.logs.add_with_level("info", "开始下载安装并校验 frpc");
        let terminal_progress = std::sync::Mutex::new(None::<DownloadProgress>);
        let install = async {
            let mut updater = self.updater.lock().await;
            updater.set_source(source);
            let result = updater
                .install_latest(|progress| {
                    if progress.active {
                        let _ = app.emit("update:progress", progress);
                    } else if let Ok(mut terminal) = terminal_progress.lock() {
                        *terminal = Some(progress);
                    }
                })
                .await;
            let info = updater.installed_info().await;
            (result, info)
        };
        let (result, info) = tokio::select! {
            biased;
            _ = cancelled => return false,
            outcome = install => outcome,
        };

        let mut operation = self.operations.lock().await;
        operation.install_cancel = None;
        if operation.closing {
            return false;
        }
        match &result {
            Ok(()) => self
                .logs
                .add_with_level("info", &format!("frpc {} 安装完成", info.version)),
            Err(err) => self
                .logs
                .add_with_level("error", &format!("frpc 安装失败：{err}")),
        }
        *self.runtime.lock().await = info;
        self.emit_state(app).await;
        if let Ok(Some(progress)) = terminal_progress.into_inner() {
            let _ = app.emit("update:progress", progress);
        }
        result.is_ok()
    }

    pub async fn startup(&self, app: &AppHandle) {
        let installed = {
            let mut operation = self.operations.lock().await;
            if operation.closing || operation.install_cancel.is_some() {
                return;
            }
            let info = self.updater.lock().await.installed_info().await;
            let installed = info.installed;
            *self.runtime.lock().await = info;
            self.emit_state(app).await;
            if operation.generation != 0 {
                return;
            }

            let settings = self.store.lock().await.settings().clone();
            if !installed && settings.auto_update {
                let (cancel, cancelled) = oneshot::channel();
                operation.install_cancel = Some(cancel);
                drop(operation);
                self.run_install(app, &settings.frpc_source, cancelled)
                    .await
            } else {
                installed
            }
        };

        let mut operation = self.operations.lock().await;
        if operation.generation != 0 || operation.closing {
            return;
        }
        let (auto_connect, has_profile) = {
            let store = self.store.lock().await;
            (
                store.settings().auto_connect,
                store.active_profile().is_some(),
            )
        };
        if auto_connect && has_profile {
            if !installed {
                self.logs
                    .add_with_level("warning", "frpc 不可用，已跳过启动时自动连接");
            } else if let Err(err) = self.start_active(&mut operation, false).await {
                self.logs
                    .add_with_level("error", &format!("启动时自动连接失败：{err}"));
            }
            self.emit_state(app).await;
        }
    }

    pub async fn shutdown(&self, app: &AppHandle) -> Result<(), String> {
        let mut operation = self.operations.lock().await;
        if operation.closing {
            return Ok(());
        }
        operation.generation += 1;
        operation.reconnect = false;
        operation.closing = true;
        if let Err(err) = self.runner.stop().await {
            operation.closing = false;
            self.logs
                .add_with_level("error", &format!("退出前停止 frpc 失败：{err}"));
            self.emit_state(app).await;
            return Err(err);
        }
        if let Some(cancel) = operation.install_cancel.take() {
            let _ = cancel.send(());
            // Let the install future drop its staging directory before exit.
            drop(self.updater.lock().await);
        }
        app.exit(0);
        Ok(())
    }
}
