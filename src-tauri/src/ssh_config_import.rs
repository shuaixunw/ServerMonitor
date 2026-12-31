use crate::models::SshConfigEntry;
use std::fs;
use std::path::{Path, PathBuf};

pub fn expand_tilde(path_str: &str) -> String {
    let trimmed = path_str.trim().trim_matches('"');
    if let Some(rest) = trimmed.strip_prefix("~/").or_else(|| trimmed.strip_prefix("~\\")) {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest).to_string_lossy().to_string();
        }
    } else if trimmed == "~" {
        if let Some(home) = dirs::home_dir() {
            return home.to_string_lossy().to_string();
        }
    }
    trimmed.to_string()
}

pub fn load_local_ssh_config() -> Vec<SshConfigEntry> {
    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };
    let config_path = home.join(".ssh").join("config");
    let Ok(content) = fs::read_to_string(&config_path) else {
        return Vec::new();
    };
    let default_user = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "root".to_string());
    let default_key = find_default_key(&home);
    parse_ssh_config_str(&content, &default_user, default_key.as_deref())
}

fn find_default_key(home: &Path) -> Option<String> {
    let ssh_dir = home.join(".ssh");
    for name in ["id_ed25519", "id_rsa", "id_ecdsa"] {
        let p = ssh_dir.join(name);
        if p.is_file() {
            return Some(p.to_string_lossy().to_string());
        }
    }
    None
}

pub fn parse_ssh_config_str(
    content: &str,
    default_user: &str,
    default_key: Option<&str>,
) -> Vec<SshConfigEntry> {
    #[derive(Default, Clone)]
    struct Block {
        aliases: Vec<String>,
        hostname: Option<String>,
        user: Option<String>,
        port: Option<u16>,
        identity_file: Option<String>,
        proxy_jump: Option<String>,
    }

    let mut blocks: Vec<Block> = Vec::new();
    let mut current: Option<Block> = None;

    for raw_line in content.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(2, |c: char| c.is_whitespace() || c == '=');
        let key = parts.next().unwrap_or("").trim().to_ascii_lowercase();
        let val = parts
            .next()
            .unwrap_or("")
            .trim()
            .trim_start_matches('=')
            .trim();
        if val.is_empty() {
            continue;
        }

        if key == "host" {
            if let Some(blk) = current.take() {
                blocks.push(blk);
            }
            let aliases: Vec<String> = val
                .split_whitespace()
                .filter(|s| !s.contains('*') && !s.contains('?') && !s.starts_with('!'))
                .map(|s| s.to_string())
                .collect();
            current = Some(Block {
                aliases,
                ..Default::default()
            });
            continue;
        }

        if let Some(ref mut blk) = current {
            match key.as_str() {
                "hostname" => blk.hostname = Some(val.trim_matches('"').to_string()),
                "user" => blk.user = Some(val.trim_matches('"').to_string()),
                "port" => {
                    if let Ok(p) = val.parse::<u16>() {
                        blk.port = Some(p);
                    }
                }
                "identityfile" => {
                    if blk.identity_file.is_none() {
                        let expanded = expand_tilde(val);
                        blk.identity_file = Some(expanded);
                    }
                }
                "proxyjump" => {
                    if val.to_ascii_lowercase() != "none" {
                        blk.proxy_jump = Some(val.trim_matches('"').to_string());
                    }
                }
                _ => {}
            }
        }
    }

    if let Some(blk) = current {
        blocks.push(blk);
    }

    let mut entries = Vec::new();
    for blk in blocks {
        for alias in blk.aliases {
            let host = blk.hostname.clone().unwrap_or_else(|| alias.clone());
            let username = blk
                .user
                .clone()
                .unwrap_or_else(|| default_user.to_string());
            let port = blk.port.unwrap_or(22);
            let identity_file = blk
                .identity_file
                .clone()
                .or_else(|| default_key.map(|s| s.to_string()));
            entries.push(SshConfigEntry {
                alias,
                host,
                port,
                username,
                identity_file,
                proxy_jump: blk.proxy_jump.clone(),
            });
        }
    }
    entries
}

pub fn default_ssh_dir() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join(".ssh"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_ssh_config() {
        let sample = r#"
# Global defaults
Host *
    ServerAliveInterval 60

Host gpu-01
    HostName 198.51.100.15
    User ubuntu
    Port 2222
    IdentityFile ~/.ssh/id_ed25519

Host win-box
    HostName 192.0.2.88
    User Administrator
    ProxyJump gpu-01
"#;
        let items = parse_ssh_config_str(sample, "fallback", Some("/home/u/.ssh/id_rsa"));
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].alias, "gpu-01");
        assert_eq!(items[0].host, "198.51.100.15");
        assert_eq!(items[0].user_port_check(), ("ubuntu", 2222));
        assert_eq!(items[1].alias, "win-box");
        assert_eq!(items[1].proxy_jump.as_deref(), Some("gpu-01"));
        assert_eq!(items[1].port, 22);
    }

    trait TestHelper {
        fn user_port_check(&self) -> (&str, u16);
    }
    impl TestHelper for SshConfigEntry {
        fn user_port_check(&self) -> (&str, u16) {
            (&self.username, self.port)
        }
    }
}
