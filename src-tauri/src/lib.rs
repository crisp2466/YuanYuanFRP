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

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, WindowEvent};

use app::App;

/// Decodes the app logo compiled into the binary. Frameless windows do not pick
/// up the exe's icon resource reliably, so the window and tray icons must be
/// set explicitly instead of depending on `default_window_icon()`.
fn app_icon() -> tauri::image::Image<'static> {
    // 32x32 is the native size Windows expects for WM_SETICON / tray icons;
    // upscaling a 512px PNG to an HICON can be ignored by the shell.
    tauri::image::Image::from_bytes(include_bytes!("../icons/32x32.png"))
        .expect("embedded app icon must be a valid PNG")
}

const DATA_DIR_NAME: &str = "YuanYuanFRP";
const PREVIOUS_DATA_DIR_NAME: &str = "cn.yuanyuan.frp";

fn config_dir(target: PathBuf) -> (PathBuf, Option<String>) {
    let legacy = target.with_file_name(PREVIOUS_DATA_DIR_NAME);
    if !legacy.is_dir() {
        return (target, None);
    }

    match migrate_config(&legacy, &target) {
        Ok(()) => (target, None),
        Err(err) => (
            legacy,
            Some(format!("无法迁移配置，继续使用原配置目录：{err}")),
        ),
    }
}

fn migrate_config(legacy: &Path, target: &Path) -> std::io::Result<()> {
    // Both folders can exist (ancient YuanYuanFRP leftovers plus the folder
    // used until this build); overlay the newer data on top of the old one.
    if target.is_dir() {
        return copy_config(legacy, target);
    }
    // A rename keeps the whole directory together. If we have to copy, publish
    // the replacement directory only after every file has been copied.
    if std::fs::rename(legacy, target).is_ok() {
        return Ok(());
    }
    let staging = target.with_file_name(format!(".yuanyuanfrp-migration-{}", id::new_id()));
    std::fs::create_dir(&staging)?;
    let result = copy_config(legacy, &staging).and_then(|()| std::fs::rename(&staging, target));
    if result.is_err() {
        let _ = std::fs::remove_dir_all(staging);
    }
    result
}

fn copy_config(from: &Path, to: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let destination = to.join(entry.file_name());
        if kind.is_dir() {
            std::fs::create_dir_all(&destination)?;
            copy_config(&entry.path(), &destination)?;
        } else if kind.is_file() {
            std::fs::copy(entry.path(), destination)?;
        } else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "旧配置目录包含无法迁移的文件",
            ));
        }
    }
    Ok(())
}

pub fn run() {
    let minimized = std::env::args_os().any(|arg| arg == "--minimized");
    let mut context = tauri::generate_context!();
    if cfg!(target_os = "macos") {
        // Draw the app chrome beneath the native AppKit window buttons.
        if let Some(window) = context
            .config_mut()
            .app
            .windows
            .iter_mut()
            .find(|window| window.label == "main")
        {
            window.decorations = true;
            window.title_bar_style = tauri::TitleBarStyle::Overlay;
            window.hidden_title = true;
            window.traffic_light_position =
                Some(tauri::utils::config::LogicalPosition { x: 21.0, y: 20.0 });
        }
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let (config_dir, migration_warning) = config_dir(
                app.path().app_config_dir()?.with_file_name(DATA_DIR_NAME),
            );
            let exe = std::env::current_exe()?;
            let app_dir = exe.parent().ok_or("找不到应用安装目录")?;
            let state = Arc::new(App::new(config_dir, app_dir));
            if let Some(warning) = migration_warning {
                state.logs.add_with_level("warning", &warning);
            }
            app.manage(state.clone());

            let settings = tauri::async_runtime::block_on(async {
                let store = state.store.lock().await;
                store.settings().clone()
            });

            if let Some(window) = app.get_webview_window("main") {
                // Taskbar / Alt-Tab icon for the frameless window.
                let _ = window.set_icon(app_icon());
                if !minimized && !settings.start_minimized {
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
                api.prevent_close();
                let window = window.clone();
                let state = window.state::<Arc<App>>().inner().clone();
                tauri::async_runtime::spawn(async move {
                    let close_to_tray = state.store.lock().await.settings().close_to_tray;
                    if close_to_tray {
                        if let Err(err) = window.hide() {
                            state
                                .logs
                                .add_with_level("error", &format!("隐藏窗口失败：{err}"));
                        }
                    } else {
                        let _ = state.shutdown(window.app_handle()).await;
                    }
                });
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
            commands::stop_all,
            commands::restart,
            commands::get_logs,
            commands::clear_logs,
            commands::validate_profile,
            commands::update_settings,
            commands::check_for_update,
            commands::check_app_update,
            commands::download_app_update,
            commands::open_app_releases,
            commands::install_update,
            commands::list_frpc_versions,
            commands::cancel_update,
            commands::hide_window,
            commands::show_window,
            commands::quit,
            commands::open_config_file,
        ])
        .run(context)
        .expect("error while running tauri application");
}

fn build_tray(app: &tauri::AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "显示窗口", true, None::<&str>)?;
    let start = MenuItem::with_id(app, "start", "启动当前配置", true, None::<&str>)?;
    let stop = MenuItem::with_id(app, "stop", "停止当前配置", true, None::<&str>)?;
    let restart = MenuItem::with_id(app, "restart", "重启当前配置", true, None::<&str>)?;
    let stop_all = MenuItem::with_id(app, "stop-all", "停止全部进程", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;

    let menu = Menu::with_items(
        app,
        &[&show, &sep, &start, &stop, &restart, &stop_all, &sep, &quit],
    )?;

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
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }
        "start" => {
            let _ = state.start(app, None, false).await;
        }
        "stop" => {
            let _ = state.stop(app, None).await;
        }
        "restart" => {
            let _ = state.start(app, None, true).await;
        }
        "stop-all" => {
            let _ = state.stop_all(app).await;
        }
        "quit" => {
            let _ = state.shutdown(app).await;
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
            state.monitor_exit(&app).await;
        }
    });
}

/// Probe frpc locally, install it if allowed, then connect if configured.
fn spawn_startup_tasks(app: tauri::AppHandle, state: Arc<App>) {
    tauri::async_runtime::spawn(async move {
        state.startup(&app).await;
    });
}
