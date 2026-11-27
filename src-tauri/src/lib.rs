//! YuanYuanFRP — a lightweight visual FRP client.

mod app;
mod autostart;
mod commands;
mod id;
mod loghub;
mod runner;
mod store;
mod toml;
mod types;
pub mod uninstall;
mod update;
mod validation;

use std::sync::Arc;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, WindowEvent};

use app::App;
use types::{DownloadProgress, STATUS_RUNNING};

/// Decodes the app logo compiled into the binary. Frameless windows do not pick
/// up the exe's icon resource reliably, so the window and tray icons must be
/// set explicitly instead of depending on `default_window_icon()`.
fn app_icon() -> tauri::image::Image<'static> {
    // 32x32 is the native size Windows expects for WM_SETICON / tray icons;
    // upscaling a 512px PNG to an HICON can be ignored by the shell.
    tauri::image::Image::from_bytes(include_bytes!("../icons/32x32.png"))
        .expect("embedded app icon must be a valid PNG")
}

fn config_dir() -> std::path::PathBuf {
    let root = dirs::config_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    let target = root.join("cn.yuanyuan.frp");
    let legacy = root.join("YuanYuanFRP");

    // Tauri's NSIS uninstaller deletes `$APPDATA\<bundle id>` when the user
    // checks "Delete app data". Earlier builds used a custom folder name, so
    // the checkbox never touched our config. Move existing data to the
    // standard location to make that option actually work.
    if !target.exists() && legacy.exists() {
        if std::fs::rename(&legacy, &target).is_err() {
            copy_tree(&legacy, &target);
        }
    }
    let _ = std::fs::create_dir_all(&target);
    target
}

fn copy_tree(from: &std::path::Path, to: &std::path::Path) {
    if std::fs::create_dir_all(to).is_err() {
        return;
    }
    if let Ok(entries) = std::fs::read_dir(from) {
        for entry in entries.flatten() {
            let src = entry.path();
            let dst = to.join(entry.file_name());
            if src.is_dir() {
                copy_tree(&src, &dst);
            } else {
                let _ = std::fs::copy(&src, &dst);
            }
        }
    }
}

fn app_dir() -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| std::path::PathBuf::from("."))
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .setup(|app| {
            let state = Arc::new(App::new(config_dir(), app_dir()));
            app.manage(state.clone());

            let settings = tauri::async_runtime::block_on(async {
                let store = state.store.lock().await;
                store.settings().clone()
            });

            if let Some(window) = app.get_webview_window("main") {
                // Taskbar / Alt-Tab icon for the frameless window.
                let _ = window.set_icon(app_icon());
                if !settings.start_minimized {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }

            build_tray(app.handle())?;
            spawn_log_pump(app.handle().clone(), state.clone());
            spawn_process_monitor(app.handle().clone(), state.clone());
            spawn_startup_tasks(app.handle().clone(), state.clone());

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                // Closing hides to the tray; the process keeps running.
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::save_profile,
            commands::delete_profile,
            commands::duplicate_profile,
            commands::activate_profile,
            commands::start,
            commands::stop,
            commands::restart,
            commands::get_logs,
            commands::clear_logs,
            commands::validate_profile,
            commands::update_settings,
            commands::check_for_update,
            commands::install_update,
            commands::hide_window,
            commands::show_window,
            commands::quit,
            commands::open_config_file,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn build_tray(app: &tauri::AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "显示窗口", true, None::<&str>)?;
    let start = MenuItem::with_id(app, "start", "启动", true, None::<&str>)?;
    let stop = MenuItem::with_id(app, "stop", "停止", true, None::<&str>)?;
    let restart = MenuItem::with_id(app, "restart", "重启", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;

    let menu = Menu::with_items(app, &[&show, &sep, &start, &stop, &restart, &sep, &quit])?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .tooltip("YuanYuanFRP")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let id = event.id().as_ref().to_string();
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                handle_tray_action(&app, &id).await;
            });
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.unminimize();
                    let _ = window.set_focus();
                }
            }
        });

    // Use the same embedded logo as the window so the tray never falls back to
    // a blank/default icon when no runtime default window icon is available.
    builder = builder.icon(app_icon());
    builder.build(app)?;
    Ok(())
}

async fn handle_tray_action(app: &tauri::AppHandle, action: &str) {
    let Some(state) = app.try_state::<Arc<App>>() else {
        return;
    };
    let state = state.inner().clone();

    match action {
        "show" => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }
        "start" => {
            let _ = state.start_active().await;
            state.emit_state(app).await;
        }
        "stop" => {
            state.mark_user_stopped();
            let _ = state.runner.stop().await;
            state.refresh_runtime().await;
            state.emit_state(app).await;
        }
        "restart" => {
            let _ = state.restart_active().await;
            state.emit_state(app).await;
        }
        "quit" => {
            let _ = state.runner.stop().await;
            app.exit(0);
        }
        _ => {}
    }
}

/// Flushes buffered frpc output to the UI every 200ms.
fn spawn_log_pump(app: tauri::AppHandle, state: Arc<App>) {
    tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_millis(200));
        loop {
            ticker.tick().await;
            let batch = state.logs.take_batch();
            if !batch.is_empty() {
                let _ = app.emit("logs:batch", batch);
            }
        }
    });
}

/// Watches the frpc child process so a self-exit (e.g. login failure) is
/// reflected in the UI instead of leaving it stuck on "running".
fn spawn_process_monitor(app: tauri::AppHandle, state: Arc<App>) {
    tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_millis(1000));
        loop {
            ticker.tick().await;
            if state.runner.check_exit().await {
                state.refresh_runtime().await;
                state.emit_state(&app).await;
                // frpc dropped on its own (server unreachable, network change…).
                state.spawn_auto_reconnect(app.clone());
            }
        }
    });
}

/// Startup work: initial state, optional frpc auto-install, optional connect.
fn spawn_startup_tasks(app: tauri::AppHandle, state: Arc<App>) {
    tauri::async_runtime::spawn(async move {
        // Publish the initial runtime snapshot.
        state.refresh_runtime().await;
        state.emit_state(&app).await;

        let settings = {
            let store = state.store.lock().await;
            store.settings().clone()
        };

        if settings.auto_update {
            let needs_install = {
                let updater = state.updater.lock().await;
                !updater.is_installed()
            };
            if needs_install && state.runner.status().await != STATUS_RUNNING {
                if let Err(err) = state.spawn_install(app.clone()) {
                    let _ = app.emit(
                        "update:progress",
                        DownloadProgress {
                            active: false,
                            stage: "error".into(),
                            error: err,
                            ..Default::default()
                        },
                    );
                }
            }
        }

        if settings.auto_connect {
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            let has_active = {
                let store = state.store.lock().await;
                store.active_profile().is_some()
            };
            if has_active {
                let _ = state.start_active().await;
                state.emit_state(&app).await;
            }
        }
    });
}
