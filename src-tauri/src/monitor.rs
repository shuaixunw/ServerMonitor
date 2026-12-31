use crate::collectors::{
    linux_exec_cmd, parse_poll_block, parse_static_block, windows_encoded_loader_cmd, PrevCounters,
    POLL_BEGIN, POLL_END, STATIC_BEGIN, STATIC_END, WINDOWS_COLLECTOR_SCRIPT, WINDOWS_SCRIPT_EOF,
};
use crate::models::{
    AuthType, ConnectionStatus, DetectedOs, HistoryPoint, OsHint, RuntimeJumpHost,
    RuntimeServerConfig, ServerMetricsSnapshot, TestConnectionResult,
};
use crate::ssh_config_import::expand_tilde;
use russh::client::{self, Handle};
use russh::keys::{load_secret_key, PrivateKeyWithHashAlg, PublicKeyOrCertificate};
use russh::{Channel, ChannelMsg, Disconnect};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};
use tokio::sync::{watch, Mutex, Notify, RwLock};
use tokio::task::JoinHandle;
use tokio::time::timeout;

const MAX_HISTORY_POINTS: usize = 60;
const MAX_READ_BUFFER_BYTES: usize = 2 * 1024 * 1024;

struct SshClientHandler;

impl client::Handler for SshClientHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        _server_public_key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        Ok(true)
    }
}

struct ConnectedSession {
    target: Handle<SshClientHandler>,
    _jump: Option<Handle<SshClientHandler>>,
}

impl ConnectedSession {
    async fn disconnect(self) {
        let _ = self
            .target
            .disconnect(Disconnect::ByApplication, "bye", "en")
            .await;
        if let Some(j) = self._jump {
            let _ = j.disconnect(Disconnect::ByApplication, "bye", "en").await;
        }
    }
}

struct WorkerHandle {
    cancel_tx: watch::Sender<bool>,
    join: JoinHandle<()>,
}

pub struct MonitorManager {
    app: AppHandle,
    snapshots: Arc<RwLock<HashMap<String, ServerMetricsSnapshot>>>,
    workers: Mutex<HashMap<String, WorkerHandle>>,
    interval_tx: watch::Sender<u64>,
    refresh_notify: Arc<Notify>,
}

impl MonitorManager {
    pub fn new(app: AppHandle, initial_interval_secs: u64) -> Self {
        let (interval_tx, _) = watch::channel(initial_interval_secs.clamp(3, 60));
        Self {
            app,
            snapshots: Arc::new(RwLock::new(HashMap::new())),
            workers: Mutex::new(HashMap::new()),
            interval_tx,
            refresh_notify: Arc::new(Notify::new()),
        }
    }

    pub async fn set_poll_interval(&self, secs: u64) {
        let _ = self.interval_tx.send(secs.clamp(3, 60));
    }

    pub fn trigger_refresh_all(&self) {
        self.refresh_notify.notify_waiters();
    }

    pub async fn get_all_snapshots(&self) -> Vec<ServerMetricsSnapshot> {
        let map = self.snapshots.read().await;
        map.values().cloned().collect()
    }

    pub async fn sync_servers(&self, servers: Vec<RuntimeServerConfig>) {
        let active_ids: HashMap<String, RuntimeServerConfig> = servers
            .into_iter()
            .map(|s| (s.id.clone(), s))
            .collect();

        // Stop workers no longer present
        let to_remove: Vec<String> = {
            let w = self.workers.lock().await;
            w.keys()
                .filter(|id| !active_ids.contains_key(*id))
                .cloned()
                .collect()
        };
        for id in to_remove {
            self.stop_server(&id).await;
            self.snapshots.write().await.remove(&id);
        }

        // Start or restart each server
        for (_, srv) in active_ids {
            self.upsert_server(srv).await;
        }
    }

    pub async fn upsert_server(&self, srv: RuntimeServerConfig) {
        self.stop_server(&srv.id).await;

        if !srv.enabled {
            let snap = ServerMetricsSnapshot {
                server_id: srv.id.clone(),
                status: ConnectionStatus::Paused,
                status_message: Some("已暂停监控".to_string()),
                ..Default::default()
            };
            self.snapshots
                .write()
                .await
                .insert(srv.id.clone(), snap.clone());
            let _ = self.app.emit("metrics:update", &snap);
            return;
        }

        // Seed connecting snapshot preserving existing history if any
        {
            let mut map = self.snapshots.write().await;
            let entry = map.entry(srv.id.clone()).or_insert_with(|| {
                ServerMetricsSnapshot {
                    server_id: srv.id.clone(),
                    ..Default::default()
                }
            });
            entry.status = ConnectionStatus::Connecting;
            entry.status_message = Some("正在建立 SSH 连接...".to_string());
            let _ = self.app.emit("metrics:update", &*entry);
        }

        let (cancel_tx, cancel_rx) = watch::channel(false);
        let interval_rx = self.interval_tx.subscribe();
        let refresh_notify = self.refresh_notify.clone();
        let snapshots = self.snapshots.clone();
        let app = self.app.clone();
        let server_id = srv.id.clone();

        let join = tokio::spawn(async move {
            run_server_worker(
                srv,
                app,
                snapshots,
                interval_rx,
                refresh_notify,
                cancel_rx,
            )
            .await;
        });

        self.workers
            .lock()
            .await
            .insert(server_id, WorkerHandle { cancel_tx, join });
    }

    pub async fn stop_server(&self, server_id: &str) {
        let handle = self.workers.lock().await.remove(server_id);
        if let Some(h) = handle {
            let _ = h.cancel_tx.send(true);
            h.join.abort();
        }
    }

    pub async fn remove_server(&self, server_id: &str) {
        self.stop_server(server_id).await;
        self.snapshots.write().await.remove(server_id);
    }
}

async fn run_server_worker(
    srv: RuntimeServerConfig,
    app: AppHandle,
    snapshots: Arc<RwLock<HashMap<String, ServerMetricsSnapshot>>>,
    mut interval_rx: watch::Receiver<u64>,
    refresh_notify: Arc<Notify>,
    mut cancel_rx: watch::Receiver<bool>,
) {
    let mut backoff_secs: u64 = 3;

    loop {
        if *cancel_rx.borrow() {
            break;
        }

        update_status(
            &app,
            &snapshots,
            &srv.id,
            if backoff_secs > 3 {
                ConnectionStatus::Reconnecting
            } else {
                ConnectionStatus::Connecting
            },
            Some("正在连接 SSH...".to_string()),
        )
        .await;

        let mut inner_cancel = cancel_rx.clone();
        let conn_res = tokio::select! {
            _ = cancel_rx.changed() => break,
            r = connect_and_monitor(
                &srv,
                &app,
                &snapshots,
                &mut interval_rx,
                &refresh_notify,
                &mut inner_cancel,
            ) => r,
        };

        if *cancel_rx.borrow() {
            break;
        }

        match conn_res {
            Ok(()) => {
                backoff_secs = 3;
            }
            Err(err_msg) => {
                update_status(
                    &app,
                    &snapshots,
                    &srv.id,
                    ConnectionStatus::Error,
                    Some(err_msg),
                )
                .await;
            }
        }

        // Exponential backoff before retry, interruptible by cancel or refresh_now
        tokio::select! {
            _ = cancel_rx.changed() => break,
            _ = refresh_notify.notified() => {
                backoff_secs = 3;
            }
            _ = tokio::time::sleep(Duration::from_secs(backoff_secs)) => {
                backoff_secs = (backoff_secs * 2).min(30);
            }
        }
    }
}

async fn connect_and_monitor(
    srv: &RuntimeServerConfig,
    app: &AppHandle,
    snapshots: &Arc<RwLock<HashMap<String, ServerMetricsSnapshot>>>,
    interval_rx: &mut watch::Receiver<u64>,
    refresh_notify: &Arc<Notify>,
    cancel_rx: &mut watch::Receiver<bool>,
) -> Result<(), String> {
    let session = connect_ssh(srv).await?;

    let detected_os = match srv.os_hint {
        OsHint::Linux => DetectedOs::Linux,
        OsHint::Windows => DetectedOs::Windows,
        OsHint::Auto => detect_remote_os(&session.target).await,
    };

    let mut collector = PersistentCollector::start(&session.target, &detected_os).await?;
    let static_info = collector.read_static(&detected_os).await?;

    // Save static info immediately
    {
        let mut map = snapshots.write().await;
        let entry = map
            .entry(srv.id.clone())
            .or_insert_with(|| ServerMetricsSnapshot {
                server_id: srv.id.clone(),
                ..Default::default()
            });
        entry.detected_os = detected_os.clone();
        entry.system = static_info.system.clone();
    }

    let mut prev = PrevCounters::default();

    // Baseline poll + short 350ms delta so first displayed metrics are immediately accurate
    let baseline_raw = collector.poll(&detected_os).await?;
    let _ = parse_poll_block(&detected_os, &baseline_raw, &mut prev, Instant::now());
    tokio::time::sleep(Duration::from_millis(350)).await;

    loop {
        if *cancel_rx.borrow() {
            let _ = collector.quit(&detected_os).await;
            session.disconnect().await;
            return Ok(());
        }

        let t0 = Instant::now();
        let poll_raw = match collector.poll(&detected_os).await {
            Ok(raw) => raw,
            Err(e) => {
                session.disconnect().await;
                return Err(format!("采集连接中断: {e}"));
            }
        };
        let latency_ms = t0.elapsed().as_millis() as u64;
        let parsed = parse_poll_block(&detected_os, &poll_raw, &mut prev, Instant::now());
        let ts_ms = now_unix_ms();

        let gpu_max_pct = if parsed.gpus.is_empty() {
            None
        } else {
            parsed
                .gpus
                .iter()
                .map(|g| g.util_percent)
                .fold(None, |acc: Option<f64>, v| {
                    Some(acc.map_or(v, |a| a.max(v)))
                })
        };

        let snap_to_emit = {
            let mut map = snapshots.write().await;
            let entry = map
                .entry(srv.id.clone())
                .or_insert_with(|| ServerMetricsSnapshot {
                    server_id: srv.id.clone(),
                    ..Default::default()
                });
            entry.status = ConnectionStatus::Online;
            entry.status_message = None;
            entry.detected_os = detected_os.clone();
            entry.collected_at_ms = ts_ms;
            entry.latency_ms = Some(latency_ms);
            entry.system = static_info.system.clone();
            entry.system.uptime_secs = parsed.uptime_secs;
            entry.cpu = parsed.cpu;
            entry.memory = parsed.memory;
            entry.gpus = parsed.gpus;
            entry.disks = parsed.disks;
            entry.disk_io = parsed.disk_io;
            entry.network = parsed.network;
            entry.history.push(HistoryPoint {
                ts_ms,
                cpu_pct: entry.cpu.usage_percent,
                mem_pct: entry.memory.usage_percent,
                gpu_pct: gpu_max_pct,
                net_rx_bps: entry.network.total_rx_bytes_per_sec,
                net_tx_bps: entry.network.total_tx_bytes_per_sec,
                disk_read_bps: entry.disk_io.read_bytes_per_sec,
                disk_write_bps: entry.disk_io.write_bytes_per_sec,
            });
            if entry.history.len() > MAX_HISTORY_POINTS {
                let overflow = entry.history.len() - MAX_HISTORY_POINTS;
                entry.history.drain(0..overflow);
            }
            entry.clone()
        };

        let _ = app.emit("metrics:update", &snap_to_emit);
        update_tray_tooltip(app, snapshots).await;

        // Wait for next interval, refresh trigger, interval change, or cancellation
        let wait_secs = (*interval_rx.borrow()).clamp(3, 60);
        tokio::select! {
            _ = cancel_rx.changed() => {
                let _ = collector.quit(&detected_os).await;
                session.disconnect().await;
                return Ok(());
            }
            _ = refresh_notify.notified() => {}
            _ = interval_rx.changed() => {}
            _ = tokio::time::sleep(Duration::from_secs(wait_secs)) => {}
        }
    }
}

pub async fn test_server_connection(srv: &RuntimeServerConfig) -> TestConnectionResult {
    let t0 = Instant::now();
    let session = match connect_ssh(srv).await {
        Ok(s) => s,
        Err(e) => {
            return TestConnectionResult {
                success: false,
                latency_ms: t0.elapsed().as_millis() as u64,
                detected_os: DetectedOs::Unknown,
                hostname: String::new(),
                os_name: String::new(),
                cpu_model: String::new(),
                cpu_cores: 0,
                gpu_summary: String::new(),
                message: e,
            };
        }
    };

    let detected_os = match srv.os_hint {
        OsHint::Linux => DetectedOs::Linux,
        OsHint::Windows => DetectedOs::Windows,
        OsHint::Auto => detect_remote_os(&session.target).await,
    };

    let probe = async {
        let mut collector = PersistentCollector::start(&session.target, &detected_os).await?;
        let st = collector.read_static(&detected_os).await?;
        let poll_raw = collector.poll(&detected_os).await?;
        let _ = collector.quit(&detected_os).await;
        let mut prev = PrevCounters::default();
        let parsed = parse_poll_block(&detected_os, &poll_raw, &mut prev, Instant::now());
        Ok::<_, String>((st, parsed))
    }
    .await;

    session.disconnect().await;
    let latency_ms = t0.elapsed().as_millis() as u64;

    match probe {
        Ok((st, parsed)) => {
            let gpu_summary = if parsed.gpus.is_empty() {
                if st.has_nvidia {
                    "NVIDIA GPU (检测到驱动)".to_string()
                } else if st.has_amd {
                    "AMD GPU".to_string()
                } else {
                    "无独立 GPU".to_string()
                }
            } else {
                format!(
                    "{} × {}",
                    parsed.gpus.len(),
                    parsed.gpus[0].name
                )
            };
            TestConnectionResult {
                success: true,
                latency_ms,
                detected_os,
                hostname: st.system.hostname,
                os_name: st.system.os_name,
                cpu_model: st.system.cpu_model,
                cpu_cores: st.system.cpu_cores,
                gpu_summary,
                message: "连接成功".to_string(),
            }
        }
        Err(e) => TestConnectionResult {
            success: false,
            latency_ms,
            detected_os,
            hostname: String::new(),
            os_name: String::new(),
            cpu_model: String::new(),
            cpu_cores: 0,
            gpu_summary: String::new(),
            message: format!("SSH 已认证，但初始化采集器失败: {e}"),
        },
    }
}

fn make_ssh_config() -> Arc<client::Config> {
    let mut cfg = client::Config::default();
    cfg.keepalive_interval = Some(Duration::from_secs(15));
    cfg.keepalive_max = 3;
    cfg.inactivity_timeout = Some(Duration::from_secs(90));
    cfg.nodelay = true;
    Arc::new(cfg)
}

async fn connect_ssh(srv: &RuntimeServerConfig) -> Result<ConnectedSession, String> {
    let cfg = make_ssh_config();

    if let Some(jump) = &srv.jump_host {
        let jump_session = connect_single_jump(jump, cfg.clone()).await?;
        let tunnel = timeout(
            Duration::from_secs(15),
            jump_session.channel_open_direct_tcpip(&srv.host, srv.port as u32, "127.0.0.1", 0),
        )
        .await
        .map_err(|_| format!("跳板机转发至 {}:{} 超时", srv.host, srv.port))?
        .map_err(|e| format!("跳板机端口转发失败: {e}"))?;

        let stream = tunnel.into_stream();
        let mut target = timeout(
            Duration::from_secs(15),
            client::connect_stream(cfg, stream, SshClientHandler),
        )
        .await
        .map_err(|_| format!("经由跳板机连接 {}:{} 超时", srv.host, srv.port))?
        .map_err(|e| format!("经由跳板机握手失败: {e}"))?;

        authenticate_handle(
            &mut target,
            &srv.username,
            &srv.auth_type,
            srv.password.as_deref(),
            srv.private_key_path.as_deref(),
            srv.passphrase.as_deref(),
        )
        .await?;

        Ok(ConnectedSession {
            target,
            _jump: Some(jump_session),
        })
    } else {
        let addr = (srv.host.as_str(), srv.port);
        let mut target = timeout(
            Duration::from_secs(15),
            client::connect(cfg, addr, SshClientHandler),
        )
        .await
        .map_err(|_| format!("连接 {}:{} 超时 (15s)", srv.host, srv.port))?
        .map_err(|e| format!("TCP/SSH 连接失败: {e}"))?;

        authenticate_handle(
            &mut target,
            &srv.username,
            &srv.auth_type,
            srv.password.as_deref(),
            srv.private_key_path.as_deref(),
            srv.passphrase.as_deref(),
        )
        .await?;

        Ok(ConnectedSession {
            target,
            _jump: None,
        })
    }
}

async fn connect_single_jump(
    jump: &RuntimeJumpHost,
    cfg: Arc<client::Config>,
) -> Result<Handle<SshClientHandler>, String> {
    let addr = (jump.host.as_str(), jump.port);
    let mut handle = timeout(
        Duration::from_secs(15),
        client::connect(cfg, addr, SshClientHandler),
    )
    .await
    .map_err(|_| format!("跳板机 {}:{} 连接超时", jump.host, jump.port))?
    .map_err(|e| format!("跳板机连接失败: {e}"))?;

    authenticate_handle(
        &mut handle,
        &jump.username,
        &jump.auth_type,
        jump.password.as_deref(),
        jump.private_key_path.as_deref(),
        jump.passphrase.as_deref(),
    )
    .await
    .map_err(|e| format!("跳板机认证失败: {e}"))?;

    Ok(handle)
}

async fn authenticate_handle(
    session: &mut Handle<SshClientHandler>,
    username: &str,
    auth_type: &AuthType,
    password: Option<&str>,
    private_key_path: Option<&str>,
    passphrase: Option<&str>,
) -> Result<(), String> {
    match auth_type {
        AuthType::Password => {
            let pw = password.unwrap_or("");
            let res = timeout(
                Duration::from_secs(12),
                session.authenticate_password(username, pw),
            )
            .await
            .map_err(|_| "密码认证超时".to_string())?
            .map_err(|e| format!("密码认证错误: {e}"))?;
            if res.success() {
                return Ok(());
            }
            // Fallback to keyboard-interactive (common with PAM / hardened OpenSSH)
            if try_keyboard_interactive(session, username, pw).await? {
                return Ok(());
            }
            Err("SSH 用户名或密码被拒绝".to_string())
        }
        AuthType::PrivateKey => {
            let key_path = resolve_key_path(private_key_path)?;
            let pass = passphrase.filter(|p| !p.is_empty());
            let key_pair = load_secret_key(&key_path, pass)
                .map_err(|e| format!("读取私钥失败 ({key_path}): {e}"))?;
            let rsa_hash = session
                .best_supported_rsa_hash()
                .await
                .map_err(|e| format!("协商密钥算法失败: {e}"))?
                .flatten();
            let res = timeout(
                Duration::from_secs(12),
                session.authenticate_publickey(
                    username,
                    PrivateKeyWithHashAlg::new(Arc::new(key_pair), rsa_hash),
                ),
            )
            .await
            .map_err(|_| "密钥认证超时".to_string())?
            .map_err(|e| format!("密钥认证错误: {e}"))?;
            if res.success() {
                Ok(())
            } else {
                Err("SSH 私钥认证被服务器拒绝".to_string())
            }
        }
    }
}

async fn try_keyboard_interactive(
    session: &mut Handle<SshClientHandler>,
    username: &str,
    password: &str,
) -> Result<bool, String> {
    use russh::client::KeyboardInteractiveAuthResponse;
    let Ok(Ok(mut resp)) = timeout(
        Duration::from_secs(10),
        session.authenticate_keyboard_interactive_start(username, None),
    )
    .await
    else {
        return Ok(false);
    };

    for _ in 0..3 {
        match resp {
            KeyboardInteractiveAuthResponse::Success => return Ok(true),
            KeyboardInteractiveAuthResponse::Failure { .. } => return Ok(false),
            KeyboardInteractiveAuthResponse::InfoRequest { prompts, .. } => {
                let answers: Vec<String> = prompts.iter().map(|_| password.to_string()).collect();
                match timeout(
                    Duration::from_secs(10),
                    session.authenticate_keyboard_interactive_respond(answers),
                )
                .await
                {
                    Ok(Ok(next)) => resp = next,
                    _ => return Ok(false),
                }
            }
        }
    }
    Ok(false)
}

fn resolve_key_path(configured: Option<&str>) -> Result<String, String> {
    if let Some(p) = configured {
        let expanded = expand_tilde(p);
        if !expanded.is_empty() {
            return Ok(expanded);
        }
    }
    if let Some(home) = dirs::home_dir() {
        for cand in ["id_ed25519", "id_rsa", "id_ecdsa"] {
            let p = home.join(".ssh").join(cand);
            if p.is_file() {
                return Ok(p.to_string_lossy().to_string());
            }
        }
    }
    Err("未指定 SSH 私钥文件且 ~/.ssh 下未找到默认私钥".to_string())
}

async fn detect_remote_os(session: &Handle<SshClientHandler>) -> DetectedOs {
    let Ok(mut ch) = session.channel_open_session().await else {
        return DetectedOs::Linux;
    };
    if ch.exec(true, "uname -s").await.is_err() {
        return DetectedOs::Windows;
    }
    let mut out = String::new();
    let _ = timeout(Duration::from_secs(8), async {
        while let Some(msg) = ch.wait().await {
            match msg {
                ChannelMsg::Data { data } => {
                    out.push_str(&String::from_utf8_lossy(&data));
                }
                ChannelMsg::Eof | ChannelMsg::Close => break,
                _ => {}
            }
        }
    })
    .await;

    let upper = out.trim().to_ascii_uppercase();
    if upper.contains("LINUX") {
        DetectedOs::Linux
    } else if upper.contains("DARWIN") {
        DetectedOs::MacOs
    } else {
        DetectedOs::Windows
    }
}

struct PersistentCollector {
    channel: Channel<client::Msg>,
    buf: String,
}

impl PersistentCollector {
    async fn start(
        session: &Handle<SshClientHandler>,
        os: &DetectedOs,
    ) -> Result<Self, String> {
        let channel = session
            .channel_open_session()
            .await
            .map_err(|e| format!("打开 SSH 会话通道失败: {e}"))?;

        match os {
            DetectedOs::Windows => {
                let cmd = windows_encoded_loader_cmd();
                channel
                    .exec(true, cmd.as_str())
                    .await
                    .map_err(|e| format!("启动远程 PowerShell 采集通道失败: {e}"))?;
                let script = format!(
                    "{}\r\n{}\r\n",
                    WINDOWS_COLLECTOR_SCRIPT.replace('\n', "\r\n"),
                    WINDOWS_SCRIPT_EOF
                );
                channel
                    .data(script.as_bytes())
                    .await
                    .map_err(|e| format!("下发 Windows 采集脚本失败: {e}"))?;
            }
            _ => {
                let cmd = linux_exec_cmd();
                channel
                    .exec(true, cmd.as_str())
                    .await
                    .map_err(|e| format!("启动远程 /bin/sh 采集通道失败: {e}"))?;
            }
        }

        Ok(Self {
            channel,
            buf: String::with_capacity(4096),
        })
    }

    async fn read_static(
        &mut self,
        os: &DetectedOs,
    ) -> Result<crate::collectors::StaticProbeInfo, String> {
        let wait_secs = if matches!(os, DetectedOs::Windows) {
            35
        } else {
            12
        };
        let block = self
            .read_until_markers(STATIC_BEGIN, STATIC_END, Duration::from_secs(wait_secs))
            .await?;
        Ok(parse_static_block(&block))
    }

    async fn poll(&mut self, os: &DetectedOs) -> Result<String, String> {
        let cmd = if matches!(os, DetectedOs::Windows) {
            b"POLL\r\n".as_slice()
        } else {
            b"POLL\n".as_slice()
        };
        self.channel
            .data(cmd)
            .await
            .map_err(|e| format!("发送采集指令失败: {e}"))?;
        self.read_until_markers(POLL_BEGIN, POLL_END, Duration::from_secs(15))
            .await
    }

    async fn quit(&mut self, os: &DetectedOs) -> Result<(), String> {
        let cmd = if matches!(os, DetectedOs::Windows) {
            b"QUIT\r\n".as_slice()
        } else {
            b"QUIT\n".as_slice()
        };
        let _ = self.channel.data(cmd).await;
        let _ = self.channel.eof().await;
        let _ = self.channel.close().await;
        Ok(())
    }

    async fn read_until_markers(
        &mut self,
        begin_marker: &str,
        end_marker: &str,
        max_wait: Duration,
    ) -> Result<String, String> {
        let deadline = tokio::time::Instant::now() + max_wait;
        loop {
            if let Some(end_idx) = self.buf.find(end_marker) {
                let block_slice = &self.buf[..end_idx];
                let body = if let Some(begin_idx) = block_slice.find(begin_marker) {
                    block_slice[begin_idx + begin_marker.len()..].to_string()
                } else {
                    block_slice.to_string()
                };
                let consume_to = end_idx + end_marker.len();
                self.buf.drain(..consume_to);
                return Ok(body);
            }

            if self.buf.len() > MAX_READ_BUFFER_BYTES {
                self.buf.clear();
                return Err("远程输出异常超长，已重置会话".to_string());
            }

            let now = tokio::time::Instant::now();
            if now >= deadline {
                return Err("等待远程指标响应超时".to_string());
            }
            let remaining = deadline - now;

            match timeout(remaining, self.channel.wait()).await {
                Ok(Some(ChannelMsg::Data { data })) => {
                    self.buf.push_str(&String::from_utf8_lossy(&data));
                }
                Ok(Some(ChannelMsg::ExtendedData { .. })) => {
                    // Ignore stderr noise (e.g. non-critical warnings)
                }
                Ok(Some(ChannelMsg::Eof | ChannelMsg::Close)) | Ok(None) => {
                    return Err("远程采集通道已关闭".to_string());
                }
                Ok(Some(_)) => {}
                Err(_) => {
                    return Err("等待远程指标响应超时".to_string());
                }
            }
        }
    }
}

async fn update_status(
    app: &AppHandle,
    snapshots: &Arc<RwLock<HashMap<String, ServerMetricsSnapshot>>>,
    server_id: &str,
    status: ConnectionStatus,
    message: Option<String>,
) {
    let snap = {
        let mut map = snapshots.write().await;
        let entry = map
            .entry(server_id.to_string())
            .or_insert_with(|| ServerMetricsSnapshot {
                server_id: server_id.to_string(),
                ..Default::default()
            });
        entry.status = status;
        entry.status_message = message;
        entry.clone()
    };
    let _ = app.emit("metrics:update", &snap);
    update_tray_tooltip(app, snapshots).await;
}

async fn update_tray_tooltip(
    app: &AppHandle,
    snapshots: &Arc<RwLock<HashMap<String, ServerMetricsSnapshot>>>,
) {
    let Some(tray) = app.tray_by_id("main-tray") else {
        return;
    };
    let map = snapshots.read().await;
    let total = map.len();
    if total == 0 {
        let _ = tray.set_tooltip(Some("ServerMonitor - 远程服务器资源监控"));
        return;
    }
    let mut online = 0usize;
    let mut cpu_sum = 0.0f64;
    for snap in map.values() {
        if snap.status == ConnectionStatus::Online {
            online += 1;
            cpu_sum += snap.cpu.usage_percent;
        }
    }
    let tooltip = if online > 0 {
        format!(
            "ServerMonitor · 在线 {}/{} · 平均 CPU {:.1}%",
            online,
            total,
            cpu_sum / online as f64
        )
    } else {
        format!("ServerMonitor · 在线 0/{}", total)
    };
    let _ = tray.set_tooltip(Some(&tooltip));
}

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
