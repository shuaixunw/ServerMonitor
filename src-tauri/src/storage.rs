use crate::crypto::{decrypt_secret, encrypt_secret};
use crate::models::{
    AppConfigDisk, AppConfigView, AppSettings, JumpHostInput, JumpHostView, RuntimeJumpHost,
    RuntimeServerConfig, ServerConfigInput, ServerConfigView, StoredJumpHost, StoredServerConfig,
};
use std::fs;
use std::path::PathBuf;
use uuid::Uuid;

pub fn config_file_path() -> Result<PathBuf, String> {
    let base = dirs::config_dir()
        .ok_or_else(|| "Unable to determine config directory".to_string())?;
    let dir = base.join("ServerMonitor");
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create config dir: {e}"))?;
    Ok(dir.join("config.json"))
}

pub fn load_config_disk() -> AppConfigDisk {
    let Ok(path) = config_file_path() else {
        return AppConfigDisk::default();
    };
    let Ok(text) = fs::read_to_string(&path) else {
        return AppConfigDisk::default();
    };
    serde_json::from_str::<AppConfigDisk>(&text).unwrap_or_default()
}

pub fn save_config_disk(cfg: &AppConfigDisk) -> Result<(), String> {
    let path = config_file_path()?;
    let tmp = path.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Failed to serialize config: {e}"))?;
    fs::write(&tmp, json).map_err(|e| format!("Failed to write temp config: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Failed to finalize config file: {e}")
    })?;
    Ok(())
}

pub fn to_server_view(s: &StoredServerConfig) -> ServerConfigView {
    ServerConfigView {
        id: s.id.clone(),
        name: s.name.clone(),
        group: s.group.clone(),
        host: s.host.clone(),
        port: s.port,
        username: s.username.clone(),
        auth_type: s.auth_type.clone(),
        has_password: s.password_enc.as_ref().is_some_and(|v| !v.is_empty()),
        private_key_path: s.private_key_path.clone(),
        has_passphrase: s.passphrase_enc.as_ref().is_some_and(|v| !v.is_empty()),
        os_hint: s.os_hint.clone(),
        enabled: s.enabled,
        jump_host: s.jump_host.as_ref().map(|j| JumpHostView {
            host: j.host.clone(),
            port: j.port,
            username: j.username.clone(),
            auth_type: j.auth_type.clone(),
            has_password: j.password_enc.as_ref().is_some_and(|v| !v.is_empty()),
            private_key_path: j.private_key_path.clone(),
            has_passphrase: j.passphrase_enc.as_ref().is_some_and(|v| !v.is_empty()),
        }),
        order: s.order,
    }
}

pub fn to_config_view(disk: &AppConfigDisk) -> AppConfigView {
    let mut servers: Vec<ServerConfigView> = disk.servers.iter().map(to_server_view).collect();
    servers.sort_by_key(|s| s.order);
    AppConfigView {
        settings: disk.settings.clone(),
        servers,
    }
}

pub fn to_runtime_server(s: &StoredServerConfig) -> Result<RuntimeServerConfig, String> {
    let password = match &s.password_enc {
        Some(enc) if !enc.is_empty() => Some(decrypt_secret(enc)?),
        _ => None,
    };
    let passphrase = match &s.passphrase_enc {
        Some(enc) if !enc.is_empty() => Some(decrypt_secret(enc)?),
        _ => None,
    };
    let jump_host = match &s.jump_host {
        Some(j) => Some(RuntimeJumpHost {
            host: j.host.clone(),
            port: j.port,
            username: j.username.clone(),
            auth_type: j.auth_type.clone(),
            password: match &j.password_enc {
                Some(enc) if !enc.is_empty() => Some(decrypt_secret(enc)?),
                _ => None,
            },
            private_key_path: j.private_key_path.clone(),
            passphrase: match &j.passphrase_enc {
                Some(enc) if !enc.is_empty() => Some(decrypt_secret(enc)?),
                _ => None,
            },
        }),
        None => None,
    };

    Ok(RuntimeServerConfig {
        id: s.id.clone(),
        name: s.name.clone(),
        host: s.host.clone(),
        port: s.port,
        username: s.username.clone(),
        auth_type: s.auth_type.clone(),
        password,
        private_key_path: s.private_key_path.clone(),
        passphrase,
        os_hint: s.os_hint.clone(),
        enabled: s.enabled,
        jump_host,
    })
}

pub fn input_to_runtime_server(
    input: &ServerConfigInput,
    existing: Option<&StoredServerConfig>,
) -> Result<RuntimeServerConfig, String> {
    let stored = build_stored_server(input, existing, 0)?;
    to_runtime_server(&stored)
}

pub fn build_stored_server(
    input: &ServerConfigInput,
    existing: Option<&StoredServerConfig>,
    default_order: usize,
) -> Result<StoredServerConfig, String> {
    let id = input
        .id
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    let password_enc = resolve_secret(
        input.password.as_deref(),
        input.keep_existing_secrets,
        existing.and_then(|e| e.password_enc.as_deref()),
    )?;
    let passphrase_enc = resolve_secret(
        input.passphrase.as_deref(),
        input.keep_existing_secrets,
        existing.and_then(|e| e.passphrase_enc.as_deref()),
    )?;

    let jump_host = match &input.jump_host {
        Some(j) if !j.host.trim().is_empty() => {
            let ex_jump = existing.and_then(|e| e.jump_host.as_ref());
            Some(build_stored_jump(j, ex_jump)?)
        }
        _ => None,
    };

    let clean_name = if input.name.trim().is_empty() {
        input.host.trim().to_string()
    } else {
        input.name.trim().to_string()
    };

    Ok(StoredServerConfig {
        id,
        name: clean_name,
        group: input.group.trim().to_string(),
        host: input.host.trim().to_string(),
        port: if input.port == 0 { 22 } else { input.port },
        username: input.username.trim().to_string(),
        auth_type: input.auth_type.clone(),
        password_enc,
        private_key_path: input
            .private_key_path
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        passphrase_enc,
        os_hint: input.os_hint.clone(),
        enabled: input.enabled,
        jump_host,
        order: existing.map(|e| e.order).unwrap_or(default_order),
    })
}

fn build_stored_jump(
    input: &JumpHostInput,
    existing: Option<&StoredJumpHost>,
) -> Result<StoredJumpHost, String> {
    Ok(StoredJumpHost {
        host: input.host.trim().to_string(),
        port: if input.port == 0 { 22 } else { input.port },
        username: input.username.trim().to_string(),
        auth_type: input.auth_type.clone(),
        password_enc: resolve_secret(
            input.password.as_deref(),
            input.keep_existing_secrets,
            existing.and_then(|e| e.password_enc.as_deref()),
        )?,
        private_key_path: input
            .private_key_path
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        passphrase_enc: resolve_secret(
            input.passphrase.as_deref(),
            input.keep_existing_secrets,
            existing.and_then(|e| e.passphrase_enc.as_deref()),
        )?,
    })
}

fn resolve_secret(
    new_plain: Option<&str>,
    keep_existing: bool,
    existing_enc: Option<&str>,
) -> Result<Option<String>, String> {
    if let Some(p) = new_plain {
        if !p.is_empty() {
            return Ok(Some(encrypt_secret(p)?));
        }
    }
    if keep_existing {
        Ok(existing_enc.map(|s| s.to_string()))
    } else {
        Ok(None)
    }
}

pub fn clamp_settings(mut s: AppSettings) -> AppSettings {
    s.poll_interval_secs = s.poll_interval_secs.clamp(3, 60);
    s
}
