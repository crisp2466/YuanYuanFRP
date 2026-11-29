//! Tauri commands exposed to the Vue frontend.

use std::sync::Arc;

use tauri::{AppHandle, State};

use crate::app::App;
use crate::types::{AppState, LogEntry, Profile, RuntimeInfo, Settings, ValidationIssue};
use crate::validation::validate_profile as validate_config;

#[tauri::command]
pub async fn get_state(state: State<'_, Arc<App>>) -> Result<AppState, String> {
    Ok(state.snapshot().await)
}

#[tauri::command]
pub async fn save_profile(
    state: State<'_, Arc<App>>,
    app: AppHandle,
    profile: Profile,
) -> Result<Profile, String> {
    let operation = state.operations.lock().await;
    if operation.has_child(&profile.id).await {
        return Err("请先停止运行中的配置再修改".into());
    }

    let saved = {
        let mut store = state.store.lock().await;
        store.save_profile(profile)?
    };
    state.emit_state(&app, &operation).await;
    Ok(saved)
}

#[tauri::command]
pub async fn delete_profile(
    state: State<'_, Arc<App>>,
    app: AppHandle,
    id: String,
) -> Result<(), String> {
    let mut operation = state.operations.lock().await;
    if operation.has_child(&id).await {
        return Err("请先停止运行中的配置再删除".into());
    }
    {
        let mut store = state.store.lock().await;
        store.delete_profile(&id)?;
    }
    operation.forget_profile(&id);
    state.emit_state(&app, &operation).await;
    Ok(())
}

#[tauri::command]
pub async fn duplicate_profile(
    state: State<'_, Arc<App>>,
    app: AppHandle,
    id: String,
) -> Result<Profile, String> {
    let operation = state.operations.lock().await;
    let clone = {
        let mut store = state.store.lock().await;
        store.duplicate_profile(&id)?
    };
    state.emit_state(&app, &operation).await;
    Ok(clone)
}

#[tauri::command]
pub async fn activate_profile(
    state: State<'_, Arc<App>>,
    app: AppHandle,
    id: String,
) -> Result<(), String> {
    state.activate(&app, &id).await
}

#[tauri::command]
pub async fn start(
    state: State<'_, Arc<App>>,
    app: AppHandle,
    profile_id: Option<String>,
) -> Result<(), String> {
    state.start(&app, profile_id.as_deref(), false).await
}

#[tauri::command]
pub async fn stop(
    state: State<'_, Arc<App>>,
    app: AppHandle,
    profile_id: Option<String>,
) -> Result<(), String> {
    state.stop(&app, profile_id.as_deref()).await
}

#[tauri::command]
pub async fn stop_all(state: State<'_, Arc<App>>, app: AppHandle) -> Result<(), String> {
    state.stop_all(&app).await
}

#[tauri::command]
pub async fn restart(
    state: State<'_, Arc<App>>,
    app: AppHandle,
    profile_id: Option<String>,
) -> Result<(), String> {
    state.start(&app, profile_id.as_deref(), true).await
}

#[tauri::command]
pub async fn get_logs(state: State<'_, Arc<App>>) -> Result<Vec<LogEntry>, String> {
    Ok(state.logs.history())
}

#[tauri::command]
pub async fn clear_logs(state: State<'_, Arc<App>>) -> Result<i64, String> {
    Ok(state.logs.clear())
}

#[tauri::command]
pub async fn validate_profile(
    state: State<'_, Arc<App>>,
    profile: Profile,
) -> Result<Vec<ValidationIssue>, String> {
    Ok(state.validate(&profile).await)
}

#[tauri::command]
pub async fn update_settings(
    state: State<'_, Arc<App>>,
    app: AppHandle,
    settings: Settings,
) -> Result<(), String> {
    state.change_settings(&app, settings).await
}

#[tauri::command]
pub async fn check_for_update(
    state: State<'_, Arc<App>>,
    app: AppHandle,
) -> Result<RuntimeInfo, String> {
    state.check_for_update(&app).await
}

#[tauri::command]
pub async fn check_app_update(
    state: State<'_, Arc<App>>,
    app: AppHandle,
    on_launch: Option<bool>,
) -> Result<crate::update::AppReleaseCheck, String> {
    if on_launch.unwrap_or_default()
        && state.store.lock().await.settings().auto_check_app_updates != Some(true)
    {
        return Err("尚未允许自动检查应用更新".into());
    }
    crate::update::check_app_release(&app.package_info().version.to_string())
        .await
        .inspect_err(|err| {
            state
                .logs
                .add_with_level("warning", &format!("检查应用更新失败：{err}"));
        })
}

#[tauri::command]
pub async fn download_app_update(
    state: State<'_, Arc<App>>,
    app: AppHandle,
) -> Result<(), String> {
    state.download_app_update(&app).await
}

#[tauri::command]
pub async fn open_app_releases() -> Result<(), String> {
    let program = if cfg!(windows) {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program)
        .arg(crate::update::APP_RELEASES_PAGE)
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("无法打开 GitHub 发布页：{err}"))
}

#[tauri::command]
pub async fn install_update(
    state: State<'_, Arc<App>>,
    app: AppHandle,
    on_launch: Option<bool>,
    version: Option<String>,
) -> Result<(), String> {
    state
        .inner()
        .install(&app, on_launch.unwrap_or_default(), version)
        .await
}

#[tauri::command]
pub async fn list_frpc_versions(
    state: State<'_, Arc<App>>,
    app: AppHandle,
) -> Result<Vec<String>, String> {
    state.frpc_versions(&app).await
}

#[tauri::command]
pub async fn cancel_update(state: State<'_, Arc<App>>) -> Result<(), String> {
    state.inner().cancel_install().await
}

#[tauri::command]
pub async fn hide_window(app: AppHandle) -> Result<(), String> {
    use tauri::Manager;
    if let Some(window) = app.get_webview_window("main") {
        window.hide().map_err(|err| err.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn show_window(app: AppHandle) -> Result<(), String> {
    use tauri::Manager;
    if let Some(window) = app.get_webview_window("main") {
        window.show().map_err(|err| err.to_string())?;
        window.unminimize().map_err(|err| err.to_string())?;
        window.set_focus().map_err(|err| err.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn quit(state: State<'_, Arc<App>>, app: AppHandle) -> Result<(), String> {
    state.shutdown(&app).await
}

/// Regenerates the frpc TOML for a profile and opens it. With `reveal = true`
/// the file is selected in the file manager instead of being opened as text.
/// Returns the absolute path so callers can surface it if needed.
#[tauri::command]
pub async fn open_config_file(
    state: State<'_, Arc<App>>,
    profile_id: String,
    reveal: bool,
) -> Result<String, String> {
    let _operation = state.operations.lock().await;
    let (profile, config_root) = {
        let store = state.store.lock().await;
        let profile = if profile_id.is_empty() {
            store.active_profile()
        } else {
            store.find_profile(&profile_id).cloned()
        }
        .ok_or_else(|| "请先选择一个配置".to_string())?;
        if let Some(issue) = validate_config(&profile, store.profiles(), &profile.id).first() {
            return Err(issue.message.clone());
        }
        (profile, store.dir().to_path_buf())
    };

    // Always rewrite so the file matches the current form (including any
    // tunnels the user has disabled) rather than a stale previous run.
    let path = crate::toml::write_toml(&profile, &config_root.join("toml"))
        .map_err(|e| format!("写入配置文件失败: {}", e))?;

    launch_config_file(&path, reveal)?;
    Ok(path)
}

/// Opens a generated config with a predictable viewer, or reveals it in the
/// file manager. Only OS-builtin programs are used, so no extra capability or
/// plugin is required and no console window flashes on Windows.
fn launch_config_file(path: &str, reveal: bool) -> Result<(), String> {
    let (program, args): (&str, Vec<String>) = if cfg!(windows) {
        if reveal {
            (
                "explorer.exe",
                vec![format!("/select,{}", path.replace('/', "\\"))],
            )
        } else {
            // .toml has no default association on most Windows installs, so
            // `cmd /C start` would pop the "Open with" dialog. Notepad is
            // always present and shows the config immediately.
            ("notepad.exe", vec![path.to_string()])
        }
    } else if cfg!(target_os = "macos") {
        if reveal {
            ("open", vec!["-R".into(), path.into()])
        } else {
            ("open", vec![path.into()])
        }
    } else if reveal {
        let parent = std::path::Path::new(path)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| ".".into());
        ("xdg-open", vec![parent])
    } else {
        ("xdg-open", vec![path.into()])
    };

    std::process::Command::new(program)
        .args(&args)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("无法打开配置文件: {}", e))
}
