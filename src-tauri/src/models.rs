use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AuthType {
    Password,
    PrivateKey,
}

impl Default for AuthType {
    fn default() -> Self {
        Self::PrivateKey
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OsHint {
    Auto,
    Linux,
    Windows,
}

impl Default for OsHint {
    fn default() -> Self {
        Self::Auto
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DetectedOs {
    Unknown,
    Linux,
    Windows,
    MacOs,
}

impl Default for DetectedOs {
    fn default() -> Self {
        Self::Unknown
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionStatus {
    Disconnected,
    Connecting,
    Online,
    Reconnecting,
    Error,
    Paused,
}

impl Default for ConnectionStatus {
    fn default() -> Self {
        Self::Disconnected
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredJumpHost {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth_type: AuthType,
    pub password_enc: Option<String>,
    pub private_key_path: Option<String>,
    pub passphrase_enc: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JumpHostView {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth_type: AuthType,
    pub has_password: bool,
    pub private_key_path: Option<String>,
    pub has_passphrase: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JumpHostInput {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth_type: AuthType,
    pub password: Option<String>,
    pub private_key_path: Option<String>,
    pub passphrase: Option<String>,
    #[serde(default)]
    pub keep_existing_secrets: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredServerConfig {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub group: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth_type: AuthType,
    pub password_enc: Option<String>,
    pub private_key_path: Option<String>,
    pub passphrase_enc: Option<String>,
    #[serde(default)]
    pub os_hint: OsHint,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub jump_host: Option<StoredJumpHost>,
    #[serde(default)]
    pub order: usize,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfigView {
    pub id: String,
    pub name: String,
    pub group: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth_type: AuthType,
    pub has_password: bool,
    pub private_key_path: Option<String>,
    pub has_passphrase: bool,
    pub os_hint: OsHint,
    pub enabled: bool,
    pub jump_host: Option<JumpHostView>,
    pub order: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfigInput {
    pub id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub group: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth_type: AuthType,
    pub password: Option<String>,
    pub private_key_path: Option<String>,
    pub passphrase: Option<String>,
    #[serde(default)]
    pub keep_existing_secrets: bool,
    #[serde(default)]
    pub os_hint: OsHint,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub jump_host: Option<JumpHostInput>,
}

/// Decrypted runtime credentials (kept strictly in memory, never serialized).
#[derive(Debug, Clone)]
pub struct RuntimeJumpHost {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth_type: AuthType,
    pub password: Option<String>,
    pub private_key_path: Option<String>,
    pub passphrase: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RuntimeServerConfig {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth_type: AuthType,
    pub password: Option<String>,
    pub private_key_path: Option<String>,
    pub passphrase: Option<String>,
    pub os_hint: OsHint,
    pub enabled: bool,
    pub jump_host: Option<RuntimeJumpHost>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default = "default_poll_interval")]
    pub poll_interval_secs: u64,
    #[serde(default)]
    pub default_expanded: bool,
    #[serde(default)]
    pub always_on_top: bool,
    #[serde(default)]
    pub compact_mode: bool,
    #[serde(default = "default_true")]
    pub minimize_to_tray: bool,
}

fn default_poll_interval() -> u64 {
    5
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            poll_interval_secs: 5,
            default_expanded: false,
            always_on_top: false,
            compact_mode: false,
            minimize_to_tray: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppConfigDisk {
    #[serde(default)]
    pub settings: AppSettings,
    #[serde(default)]
    pub servers: Vec<StoredServerConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfigView {
    pub settings: AppSettings,
    pub servers: Vec<ServerConfigView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SystemInfo {
    pub hostname: String,
    pub os_name: String,
    pub kernel: String,
    pub arch: String,
    pub cpu_model: String,
    pub cpu_cores: u32,
    pub uptime_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CpuMetrics {
    pub usage_percent: f64,
    pub user_percent: f64,
    pub system_percent: f64,
    pub iowait_percent: f64,
    pub load_1: Option<f64>,
    pub load_5: Option<f64>,
    pub load_15: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MemoryMetrics {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub usage_percent: f64,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
    pub swap_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GpuMetrics {
    pub index: u32,
    pub name: String,
    pub vendor: String,
    pub util_percent: f64,
    pub mem_used_mb: f64,
    pub mem_total_mb: f64,
    pub mem_percent: f64,
    pub temp_c: Option<f64>,
    pub power_w: Option<f64>,
    pub power_limit_w: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DiskMetrics {
    pub mount: String,
    pub device: String,
    pub fs_type: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub avail_bytes: u64,
    pub usage_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DiskIoMetrics {
    pub read_bytes_per_sec: f64,
    pub write_bytes_per_sec: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NetInterfaceMetrics {
    pub name: String,
    pub rx_bytes_per_sec: f64,
    pub tx_bytes_per_sec: f64,
    pub rx_total_bytes: u64,
    pub tx_total_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NetworkMetrics {
    pub total_rx_bytes_per_sec: f64,
    pub total_tx_bytes_per_sec: f64,
    pub interfaces: Vec<NetInterfaceMetrics>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HistoryPoint {
    pub ts_ms: u64,
    pub cpu_pct: f64,
    pub mem_pct: f64,
    pub gpu_pct: Option<f64>,
    pub net_rx_bps: f64,
    pub net_tx_bps: f64,
    pub disk_read_bps: f64,
    pub disk_write_bps: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ServerMetricsSnapshot {
    pub server_id: String,
    pub status: ConnectionStatus,
    pub status_message: Option<String>,
    pub detected_os: DetectedOs,
    pub collected_at_ms: u64,
    pub latency_ms: Option<u64>,
    pub system: SystemInfo,
    pub cpu: CpuMetrics,
    pub memory: MemoryMetrics,
    pub gpus: Vec<GpuMetrics>,
    pub disks: Vec<DiskMetrics>,
    pub disk_io: DiskIoMetrics,
    pub network: NetworkMetrics,
    pub history: Vec<HistoryPoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestConnectionResult {
    pub success: bool,
    pub latency_ms: u64,
    pub detected_os: DetectedOs,
    pub hostname: String,
    pub os_name: String,
    pub cpu_model: String,
    pub cpu_cores: u32,
    pub gpu_summary: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SshConfigEntry {
    pub alias: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub identity_file: Option<String>,
    pub proxy_jump: Option<String>,
}
