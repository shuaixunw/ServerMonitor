export type AuthType = "password" | "private_key";
export type OsHint = "auto" | "linux" | "windows";
export type DetectedOs = "unknown" | "linux" | "windows" | "mac_os";
export type ConnectionStatus =
  | "disconnected"
  | "connecting"
  | "online"
  | "reconnecting"
  | "error"
  | "paused";

export interface JumpHostView {
  host: string;
  port: number;
  username: string;
  auth_type: AuthType;
  has_password: boolean;
  private_key_path: string | null;
  has_passphrase: boolean;
}

export interface JumpHostInput {
  host: string;
  port: number;
  username: string;
  auth_type: AuthType;
  password: string | null;
  private_key_path: string | null;
  passphrase: string | null;
  keep_existing_secrets: boolean;
}

export interface ServerConfigView {
  id: string;
  name: string;
  group: string;
  host: string;
  port: number;
  username: string;
  auth_type: AuthType;
  has_password: boolean;
  private_key_path: string | null;
  has_passphrase: boolean;
  os_hint: OsHint;
  enabled: boolean;
  jump_host: JumpHostView | null;
  order: number;
}

export interface ServerConfigInput {
  id: string | null;
  name: string;
  group: string;
  host: string;
  port: number;
  username: string;
  auth_type: AuthType;
  password: string | null;
  private_key_path: string | null;
  passphrase: string | null;
  keep_existing_secrets: boolean;
  os_hint: OsHint;
  enabled: boolean;
  jump_host: JumpHostInput | null;
}

export interface AppSettings {
  poll_interval_secs: number;
  default_expanded: boolean;
  always_on_top: boolean;
  compact_mode: boolean;
  minimize_to_tray: boolean;
}

export interface AppConfigView {
  settings: AppSettings;
  servers: ServerConfigView[];
}

export interface SystemInfo {
  hostname: string;
  os_name: string;
  kernel: string;
  arch: string;
  cpu_model: string;
  cpu_cores: number;
  uptime_secs: number;
}

export interface CpuMetrics {
  usage_percent: number;
  user_percent: number;
  system_percent: number;
  iowait_percent: number;
  load_1: number | null;
  load_5: number | null;
  load_15: number | null;
}

export interface MemoryMetrics {
  total_bytes: number;
  used_bytes: number;
  available_bytes: number;
  usage_percent: number;
  swap_total_bytes: number;
  swap_used_bytes: number;
  swap_percent: number;
}

export interface GpuMetrics {
  index: number;
  name: string;
  vendor: string;
  util_percent: number;
  mem_used_mb: number;
  mem_total_mb: number;
  mem_percent: number;
  temp_c: number | null;
  power_w: number | null;
  power_limit_w: number | null;
}

export interface DiskMetrics {
  mount: string;
  device: string;
  fs_type: string;
  total_bytes: number;
  used_bytes: number;
  avail_bytes: number;
  usage_percent: number;
}

export interface DiskIoMetrics {
  read_bytes_per_sec: number;
  write_bytes_per_sec: number;
}

export interface NetInterfaceMetrics {
  name: string;
  rx_bytes_per_sec: number;
  tx_bytes_per_sec: number;
  rx_total_bytes: number;
  tx_total_bytes: number;
}

export interface NetworkMetrics {
  total_rx_bytes_per_sec: number;
  total_tx_bytes_per_sec: number;
  interfaces: NetInterfaceMetrics[];
}

export interface HistoryPoint {
  ts_ms: number;
  cpu_pct: number;
  mem_pct: number;
  gpu_pct: number | null;
  net_rx_bps: number;
  net_tx_bps: number;
  disk_read_bps: number;
  disk_write_bps: number;
}

export interface ServerMetricsSnapshot {
  server_id: string;
  status: ConnectionStatus;
  status_message: string | null;
  detected_os: DetectedOs;
  collected_at_ms: number;
  latency_ms: number | null;
  system: SystemInfo;
  cpu: CpuMetrics;
  memory: MemoryMetrics;
  gpus: GpuMetrics[];
  disks: DiskMetrics[];
  disk_io: DiskIoMetrics;
  network: NetworkMetrics;
  history: HistoryPoint[];
}

export interface TestConnectionResult {
  success: boolean;
  latency_ms: number;
  detected_os: DetectedOs;
  hostname: string;
  os_name: string;
  cpu_model: string;
  cpu_cores: number;
  gpu_summary: string;
  message: string;
}

export interface SshConfigEntry {
  alias: string;
  host: string;
  port: number;
  username: string;
  identity_file: string | null;
  proxy_jump: string | null;
}
