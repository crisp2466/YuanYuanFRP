//! Tauri commands exposed to the Vue frontend.

use std::sync::Arc;

use tauri::{AppHandle, State};

use crate::app::App;
use crate::types::{
    AppState, LogEntry, Profile, RuntimeInfo, Settings, ValidationIssue, STATUS_RUNNING,
};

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
    // Refuse to edit the profile that is currently running.
    {
        let active_id = state.runner.active_profile_id().await;
        if active_id == profile.id && state.runner.status().await == STATUS_RUNNING {
            return Err("请先停止运行中的配置再修改".into());
        }
    }

    let issues = state.validate(&profile).await;
    if let Some(first) = issues.first() {
        return Err(first.message.clone());
    }

    let saved = {
        let mut store = state.store.lock().await;
        store.save_profile(profile)?
    };
    state.emit_state(&app).await;
    Ok(saved)
}

#[tauri::command]
pub async fn delete_profile(
    state: State<'_, Arc<App>>,
    app: AppHandle,
    id: String,
) -> Result<(), String> {
    {
        let active_id = state.runner.active_profile_id().await;
        if active_id == id && state.runner.status().await == STATUS_RUNNING {
            return Err("请先停止运行中的配置再删除".into());
        }
    }
    {
        let mut store = state.store.lock().await;
        store.delete_profile(&id)?;
    }
    state.emit_state(&app).await;
    Ok(())
}

#[tauri::command]
pub async fn duplicate_profile(
    state: State<'_, Arc<App>>,
    app: AppHandle,
    id: String,
) -> Result<Profile, String> {
    let clone = {
        let mut store = state.store.lock().await;
        store.duplicate_profile(&id)?
    };
    state.emit_state(&app).await;
    Ok(clone)
}

#[tauri::command]
pub async fn activate_profile(
    state: State<'_, Arc<App>>,
    app: AppHandle,
    id: String,
) -> Result<(), String> {
    let was_running = state.runner.status().await == STATUS_RUNNING;
    {
        let mut store = state.store.lock().await;
        store.set_active_profile(&id)?;
    }
    if was_running {
        state.restart_active().await?;
    }
    state.emit_state(&app).await;
    Ok(())
}

#[tauri::command]
pub async fn start(state: State<'_, Arc<App>>, app: AppHandle) -> Result<(), String> {
    let result = state.start_active().await;
    state.emit_state(&app).await;
    result
}

#[tauri::command]
pub async fn stop(state: State<'_, Arc<App>>, app: AppHandle) -> Result<(), String> {
    state.mark_user_stopped();
    state.runner.stop().await?;
    state.refresh_runtime().await;
    state.emit_state(&app).await;
    Ok(())
}

#[tauri::command]
pub async fn restart(state: State<'_, Arc<App>>, app: AppHandle) -> Result<(), String> {
    let result = state.restart_active().await;
    state.emit_state(&app).await;
    result
}

#[tauri::command]
pub async fn get_logs(state: State<'_, Arc<App>>) -> Result<Vec<LogEntry>, String> {
    Ok(state.logs.history())
}

#[tauri::command]
pub async fn clear_logs(state: State<'_, Arc<App>>) -> Result<(), String> {
    state.logs.clear();
    Ok(())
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
    {
        let mut store = state.store.lock().await;
        store.update_settings(settings.clone())?;
    }
    {
        let mut updater = state.updater.lock().await;
        updater.set_source(&settings.frpc_source);
    }
    state.apply_autostart(&settings).await?;
    state.emit_state(&app).await;
    Ok(())
}

#[tauri::command]
pub async fn check_for_update(
    state: State<'_, Arc<App>>,
    app: AppHandle,
) -> Result<RuntimeInfo, String> {
    state.refresh_runtime().await;
    state.emit_state(&app).await;
    Ok(state.runtime.lock().await.clone())
}

#[tauri::command]
pub async fn install_update(
    state: State<'_, Arc<App>>,
    app: AppHandle,
) -> Result<(), String> {
    if state.runner.status().await == STATUS_RUNNING {
        return Err("请先停止 frpc 再更新".into());
    }
    state.inner().clone().spawn_install(app)
}

#[tauri::command]
pub async fn hide_window(app: AppHandle) -> Result<(), String> {
    use tauri::Manager;
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
    Ok(())
}

#[tauri::command]
pub async fn show_window(app: AppHandle) -> Result<(), String> {
    use tauri::Manager;
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
    Ok(())
}

#[tauri::command]
pub async fn quit(app: AppHandle) -> Result<(), String> {
    app.exit(0);
    Ok(())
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
    let (profile, config_root) = {
        let store = state.store.lock().await;
        let profile = if profile_id.is_empty() {
            store.active_profile()
        } else {
            store.find_profile(&profile_id).cloned()
        }
        .ok_or_else(|| "请先选择一个配置".to_string())?;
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
