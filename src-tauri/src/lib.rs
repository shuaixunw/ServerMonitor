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
use std::sync::Arc;
use tauri::{Manager, State};
use tokio::sync::Mutex;

pub struct AppState {
    pub config: Mutex<AppConfigDisk>,
    pub monitor: Arc<MonitorManager>,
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
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_always_on_top(clean.always_on_top);
    }
    Ok(clean)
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

            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_always_on_top(always_on_top);
            }

            let monitor = Arc::new(MonitorManager::new(app.handle().clone(), poll_interval));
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
            });
            Ok(())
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
            refresh_all_now,
            test_connection,
            list_ssh_config_entries,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
