mod collectors;
mod crypto;
mod models;
mod monitor;
mod ssh_config_import;
mod storage;

use crate::models::{
    AppConfigDisk, AppConfigView, AppSettings, ServerConfigInput, ServerMetricsSnapshot,
    SshConfigEntry, TestConnectionResult,
};
use crate::monitor::{test_server_connection, MonitorManager};
use crate::ssh_config_import::{default_ssh_dir, load_local_ssh_config};
use crate::storage::{
    build_stored_server, clamp_settings, config_file_path, input_to_runtime_server,
    load_config_disk, save_config_disk, to_config_view, to_runtime_server,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, State, WindowEvent};
use tokio::sync::Mutex;

pub struct AppState {
    pub config: Mutex<AppConfigDisk>,
    pub monitor: Arc<MonitorManager>,
    pub minimize_to_tray: Arc<AtomicBool>,
    pub tray_toggle_item: CheckMenuItem<tauri::Wry>,
}

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

fn toggle_main_window(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let visible = win.is_visible().unwrap_or(false);
        let minimized = win.is_minimized().unwrap_or(false);
        if visible && !minimized {
            let _ = win.hide();
        } else {
            let _ = win.unminimize();
            let _ = win.show();
            let _ = win.set_focus();
        }
    }
}

#[tauri::command]
async fn get_app_config(state: State<'_, AppState>) -> Result<AppConfigView, String> {
    let cfg = state.config.lock().await;
    Ok(to_config_view(&cfg))
}

#[tauri::command]
async fn get_config_path() -> Result<String, String> {
    Ok(config_file_path()?.to_string_lossy().to_string())
}

#[tauri::command]
async fn get_default_ssh_dir() -> Option<String> {
    default_ssh_dir().map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
async fn get_all_snapshots(state: State<'_, AppState>) -> Result<Vec<ServerMetricsSnapshot>, String> {
    Ok(state.monitor.get_all_snapshots().await)
}

#[tauri::command]
async fn save_server(
    state: State<'_, AppState>,
    input: ServerConfigInput,
) -> Result<AppConfigView, String> {
    if input.host.trim().is_empty() {
        return Err("服务器地址不能为空".to_string());
    }
    if input.username.trim().is_empty() {
        return Err("SSH 用户名不能为空".to_string());
    }

    let (view, runtime) = {
        let mut cfg = state.config.lock().await;
        let existing_idx = input
            .id
            .as_ref()
            .and_then(|id| cfg.servers.iter().position(|s| &s.id == id));

        let next_order = cfg.servers.len();
        let stored = match existing_idx {
            Some(idx) => {
                let existing = &cfg.servers[idx];
                build_stored_server(&input, Some(existing), existing.order)?
            }
            None => build_stored_server(&input, None, next_order)?,
        };

        let runtime = to_runtime_server(&stored)?;
        if let Some(idx) = existing_idx {
            cfg.servers[idx] = stored;
        } else {
            cfg.servers.push(stored);
        }
        save_config_disk(&cfg)?;
        (to_config_view(&cfg), runtime)
    };

    state.monitor.upsert_server(runtime).await;
    Ok(view)
}

#[tauri::command]
async fn delete_server(
    state: State<'_, AppState>,
    server_id: String,
) -> Result<AppConfigView, String> {
    let view = {
        let mut cfg = state.config.lock().await;
        cfg.servers.retain(|s| s.id != server_id);
        for (i, s) in cfg.servers.iter_mut().enumerate() {
            s.order = i;
        }
        save_config_disk(&cfg)?;
        to_config_view(&cfg)
    };

    state.monitor.remove_server(&server_id).await;
    Ok(view)
}

#[tauri::command]
async fn toggle_server(
    state: State<'_, AppState>,
    server_id: String,
    enabled: bool,
) -> Result<AppConfigView, String> {
    let (view, runtime) = {
        let mut cfg = state.config.lock().await;
        let srv = cfg
            .servers
            .iter_mut()
            .find(|s| s.id == server_id)
            .ok_or_else(|| "未找到指定服务器".to_string())?;
        srv.enabled = enabled;
        let runtime = to_runtime_server(srv)?;
        save_config_disk(&cfg)?;
        (to_config_view(&cfg), runtime)
    };

    state.monitor.upsert_server(runtime).await;
    Ok(view)
}

#[tauri::command]
async fn reorder_servers(
    state: State<'_, AppState>,
    ordered_ids: Vec<String>,
) -> Result<AppConfigView, String> {
    let mut cfg = state.config.lock().await;
    for (idx, id) in ordered_ids.iter().enumerate() {
        if let Some(s) = cfg.servers.iter_mut().find(|s| &s.id == id) {
            s.order = idx;
        }
    }
    cfg.servers.sort_by_key(|s| s.order);
    save_config_disk(&cfg)?;
    Ok(to_config_view(&cfg))
}

#[tauri::command]
async fn update_settings(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    let clean = clamp_settings(settings);
    {
        let mut cfg = state.config.lock().await;
        cfg.settings = clean.clone();
        save_config_disk(&cfg)?;
    }
    state.monitor.set_poll_interval(clean.poll_interval_secs).await;
    state
        .minimize_to_tray
        .store(clean.minimize_to_tray, Ordering::Relaxed);
    let _ = state.tray_toggle_item.set_checked(clean.minimize_to_tray);
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_always_on_top(clean.always_on_top);
    }
    Ok(clean)
}

#[tauri::command]
async fn hide_to_tray(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        win.hide().map_err(|e| format!("隐藏到托盘失败: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
async fn refresh_all_now(state: State<'_, AppState>) -> Result<(), String> {
    state.monitor.trigger_refresh_all();
    Ok(())
}

#[tauri::command]
async fn test_connection(
    state: State<'_, AppState>,
    input: ServerConfigInput,
) -> Result<TestConnectionResult, String> {
    if input.host.trim().is_empty() || input.username.trim().is_empty() {
        return Err("请先填写服务器地址和用户名".to_string());
    }
    let runtime = {
        let cfg = state.config.lock().await;
        let existing = input
            .id
            .as_ref()
            .and_then(|id| cfg.servers.iter().find(|s| &s.id == id));
        input_to_runtime_server(&input, existing)?
    };
    Ok(test_server_connection(&runtime).await)
}

#[tauri::command]
async fn list_ssh_config_entries() -> Vec<SshConfigEntry> {
    load_local_ssh_config()
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let disk = load_config_disk();
            let poll_interval = disk.settings.poll_interval_secs.clamp(3, 60);
            let always_on_top = disk.settings.always_on_top;
            let minimize_to_tray_init = disk.settings.minimize_to_tray;

            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_always_on_top(always_on_top);
            }

            let monitor = Arc::new(MonitorManager::new(app.handle().clone(), poll_interval));
            let minimize_to_tray = Arc::new(AtomicBool::new(minimize_to_tray_init));

            // System tray menu & icon
            let show_item = MenuItem::with_id(app, "tray_show", "显示主窗口", true, None::<&str>)?;
            let refresh_item =
                MenuItem::with_id(app, "tray_refresh", "立即刷新全部", true, None::<&str>)?;
            let toggle_tray_item = CheckMenuItem::with_id(
                app,
                "tray_toggle_min",
                "关闭/最小化时隐藏到托盘",
                true,
                minimize_to_tray_init,
                None::<&str>,
            )?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_item =
                MenuItem::with_id(app, "tray_quit", "退出 ServerMonitor", true, None::<&str>)?;

            let tray_menu = Menu::with_items(
                app,
                &[&show_item, &refresh_item, &toggle_tray_item, &sep, &quit_item],
            )?;

            let mut tray_builder = TrayIconBuilder::with_id("main-tray")
                .menu(&tray_menu)
                .tooltip("ServerMonitor - 远程服务器资源监控")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "tray_show" => show_main_window(app),
                    "tray_refresh" => {
                        let state = app.state::<AppState>();
                        state.monitor.trigger_refresh_all();
                    }
                    "tray_toggle_min" => {
                        let app_handle = app.clone();
                        tauri::async_runtime::spawn(async move {
                            let state = app_handle.state::<AppState>();
                            let next = !state.minimize_to_tray.load(Ordering::Relaxed);
                            state.minimize_to_tray.store(next, Ordering::Relaxed);
                            let _ = state.tray_toggle_item.set_checked(next);
                            let updated = {
                                let mut cfg = state.config.lock().await;
                                cfg.settings.minimize_to_tray = next;
                                let _ = save_config_disk(&cfg);
                                cfg.settings.clone()
                            };
                            let _ = app_handle.emit("settings:updated", &updated);
                        });
                    }
                    "tray_quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        toggle_main_window(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            let _tray = tray_builder.build(app)?;

            let initial_runtimes: Vec<_> = disk
                .servers
                .iter()
                .filter_map(|s| to_runtime_server(s).ok())
                .collect();

            let monitor_clone = monitor.clone();
            tauri::async_runtime::spawn(async move {
                monitor_clone.sync_servers(initial_runtimes).await;
            });

            app.manage(AppState {
                config: Mutex::new(disk),
                monitor,
                minimize_to_tray,
                tray_toggle_item: toggle_tray_item,
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            let Some(state) = window.try_state::<AppState>() else {
                return;
            };
            if !state.minimize_to_tray.load(Ordering::Relaxed) {
                return;
            }
            match event {
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let _ = window.hide();
                }
                WindowEvent::Resized(_) => {
                    if window.is_visible().unwrap_or(false)
                        && window.is_minimized().unwrap_or(false)
                    {
                        let _ = window.hide();
                    }
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_app_config,
            get_config_path,
            get_default_ssh_dir,
            get_all_snapshots,
            save_server,
            delete_server,
            toggle_server,
            reorder_servers,
            update_settings,
            hide_to_tray,
            refresh_all_now,
            test_connection,
            list_ssh_config_entries,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
