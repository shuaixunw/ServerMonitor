import React, { useState } from "react";
import {
  Activity,
  ArrowDown,
  ArrowUp,
  ChevronDown,
  ChevronUp,
  Clock,
  Cpu,
  Edit3,
  HardDrive,
  Layers,
  MemoryStick,
  Monitor,
  Network,
  Pause,
  Play,
  Route,
  Terminal,
  Thermometer,
  Trash2,
  Zap,
} from "lucide-react";
import type { ServerConfigView, ServerMetricsSnapshot } from "../types";
import {
  formatAgo,
  formatBytes,
  formatSpeed,
  formatUptime,
  formatVramPair,
  getUsageColor,
  getUsageLevel,
} from "../utils/format";
import { Sparkline } from "./Sparkline";

interface ServerCardProps {
  server: ServerConfigView;
  snapshot?: ServerMetricsSnapshot;
  expanded: boolean;
  compact: boolean;
  nowMs: number;
  isDemo: boolean;
  canMoveUp: boolean;
  canMoveDown: boolean;
  onToggleExpand: () => void;
  onToggleEnabled: () => void;
  onEdit: () => void;
  onDelete: () => void;
  onMove: (dir: -1 | 1) => void;
}

export const ServerCard: React.FC<ServerCardProps> = ({
  server,
  snapshot,
  expanded,
  compact,
  nowMs,
  isDemo,
  canMoveUp,
  canMoveDown,
  onToggleExpand,
  onToggleEnabled,
  onEdit,
  onDelete,
  onMove,
}) => {
  const [confirmDelete, setConfirmDelete] = useState(false);

  const status = snapshot?.status ?? (server.enabled ? "connecting" : "paused");
  const isOnline = status === "online";
  const detectedOs =
    snapshot?.detected_os && snapshot.detected_os !== "unknown"
      ? snapshot.detected_os
      : server.os_hint === "windows"
      ? "windows"
      : server.os_hint === "linux"
      ? "linux"
      : "unknown";

  const cpuPct = snapshot?.cpu.usage_percent ?? 0;
  const memPct = snapshot?.memory.usage_percent ?? 0;
  const gpus = snapshot?.gpus ?? [];
  const hasGpu = gpus.length > 0;
  const primaryGpu = hasGpu
    ? gpus.reduce((a, b) => (b.util_percent > a.util_percent ? b : a), gpus[0])
    : null;
  const disks = snapshot?.disks ?? [];
  const primaryDisk = disks[0] ?? null;
  const history = snapshot?.history ?? [];

  const cpuSeries = history.map((h) => h.cpu_pct);
  const memSeries = history.map((h) => h.mem_pct);
  const gpuSeries = history.map((h) => h.gpu_pct ?? 0);
  const netRxSeries = history.map((h) => h.net_rx_bps);
  const netTxSeries = history.map((h) => h.net_tx_bps);
  const diskRSeries = history.map((h) => h.disk_read_bps);
  const diskWSeries = history.map((h) => h.disk_write_bps);

  const statusLabel: Record<string, string> = {
    online: "在线",
    connecting: "连接中",
    reconnecting: "重连中",
    error: "连接异常",
    paused: "已暂停",
    disconnected: "未连接",
  };

  return (
    <div
      className={`server-card status-${status} ${expanded ? "is-expanded" : ""} ${
        compact ? "is-compact" : ""
      }`}
    >
      {/* Always-visible Summary Bar */}
      <div
        className="server-summary"
        onClick={onToggleExpand}
        role="button"
        tabIndex={0}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            onToggleExpand();
          }
        }}
      >
        {/* Identity */}
        <div className="col-identity">
          <div className="identity-top">
            <span
              className={`status-dot dot-${status}`}
              title={statusLabel[status] ?? status}
            />
            <span className="server-name" title={server.name}>
              {server.name}
            </span>
            <span className={`os-badge os-${detectedOs}`}>
              {detectedOs === "windows" ? (
                <>
                  <Monitor size={11} />
                  <span>Win</span>
                </>
              ) : (
                <>
                  <Terminal size={11} />
                  <span>Linux</span>
                </>
              )}
            </span>
            {server.group && <span className="group-tag">{server.group}</span>}
            {server.jump_host && (
              <span
                className="jump-badge"
                title={`经由跳板机 ${server.jump_host.username}@${server.jump_host.host}:${server.jump_host.port}`}
              >
                <Route size={10} />
                <span>跳板</span>
              </span>
            )}
          </div>
          <div className="identity-sub">
            <span className="mono-muted">
              {server.username}@{server.host}
              {server.port !== 22 ? `:${server.port}` : ""}
            </span>
            {isOnline && snapshot ? (
              <>
                <span className="dot-sep">·</span>
                <span className="mono-muted" title="SSH 单次采集延迟">
                  {snapshot.latency_ms ?? "--"}ms
                </span>
                <span className="dot-sep">·</span>
                <span className="mono-muted" title="运行时间">
                  <Clock size={10} className="inline-icon" />{" "}
                  {formatUptime(snapshot.system.uptime_secs)}
                </span>
              </>
            ) : (
              <>
                <span className="dot-sep">·</span>
                <span
                  className={`status-text text-${status}`}
                  title={snapshot?.status_message ?? ""}
                >
                  {snapshot?.status_message || statusLabel[status]}
                </span>
              </>
            )}
          </div>
        </div>

        {/* Metrics Summary Grid */}
        <div className="col-metrics">
          {/* CPU */}
          <div className="metric-cell">
            <div className="metric-head">
              <span className="metric-label">
                <Cpu size={12} /> CPU
              </span>
              <span
                className={`metric-val lvl-${getUsageLevel(cpuPct)}`}
              >
                {isOnline ? `${cpuPct.toFixed(1)}%` : "--"}
              </span>
            </div>
            <div className="bar-track">
              <div
                className="bar-fill"
                style={{
                  width: `${isOnline ? Math.min(100, cpuPct) : 0}%`,
                  backgroundColor: getUsageColor(cpuPct, "#38bdf8"),
                }}
              />
            </div>
            {!compact && (
              <div className="metric-foot">
                <span>
                  {snapshot?.system.cpu_cores
                    ? `${snapshot.system.cpu_cores} 核`
                    : "--"}
                </span>
                {snapshot?.cpu.load_1 !== null &&
                  snapshot?.cpu.load_1 !== undefined && (
                    <span>负载 {snapshot.cpu.load_1.toFixed(2)}</span>
                  )}
              </div>
            )}
          </div>

          {/* Memory */}
          <div className="metric-cell">
            <div className="metric-head">
              <span className="metric-label">
                <MemoryStick size={12} /> 内存
              </span>
              <span className={`metric-val lvl-${getUsageLevel(memPct)}`}>
                {isOnline ? `${memPct.toFixed(1)}%` : "--"}
              </span>
            </div>
            <div className="bar-track">
              <div
                className="bar-fill"
                style={{
                  width: `${isOnline ? Math.min(100, memPct) : 0}%`,
                  backgroundColor: getUsageColor(memPct, "#10b981"),
                }}
              />
            </div>
            {!compact && (
              <div className="metric-foot">
                <span>
                  {isOnline && snapshot
                    ? `${formatBytes(snapshot.memory.used_bytes)} / ${formatBytes(
                        snapshot.memory.total_bytes
                      )}`
                    : "--"}
                </span>
              </div>
            )}
          </div>

          {/* GPU (auto-adaptive) */}
          <div className={`metric-cell ${!hasGpu ? "metric-muted" : ""}`}>
            <div className="metric-head">
              <span className="metric-label">
                <Layers size={12} /> GPU
                {gpus.length > 1 && (
                  <span className="gpu-count-pill">×{gpus.length}</span>
                )}
              </span>
              <span
                className={`metric-val ${
                  hasGpu && primaryGpu
                    ? `lvl-${getUsageLevel(primaryGpu.util_percent)}`
                    : "lvl-none"
                }`}
              >
                {isOnline && hasGpu && primaryGpu
                  ? `${primaryGpu.util_percent.toFixed(0)}%`
                  : isOnline
                  ? "无"
                  : "--"}
              </span>
            </div>
            <div className="bar-track">
              <div
                className="bar-fill"
                style={{
                  width: `${
                    isOnline && primaryGpu
                      ? Math.min(100, primaryGpu.util_percent)
                      : 0
                  }%`,
                  backgroundColor: primaryGpu
                    ? getUsageColor(primaryGpu.util_percent, "#a78bfa")
                    : "transparent",
                }}
              />
            </div>
            {!compact && (
              <div className="metric-foot">
                {isOnline && primaryGpu ? (
                  <>
                    <span>
                      显存 {primaryGpu.mem_percent.toFixed(0)}%
                    </span>
                    {primaryGpu.temp_c !== null && (
                      <span>{Math.round(primaryGpu.temp_c)}°C</span>
                    )}
                  </>
                ) : (
                  <span>{isOnline ? "未检测到独立显卡" : "--"}</span>
                )}
              </div>
            )}
          </div>

          {/* Disk */}
          <div className="metric-cell">
            <div className="metric-head">
              <span className="metric-label">
                <HardDrive size={12} /> 磁盘
              </span>
              <span
                className={`metric-val ${
                  primaryDisk
                    ? `lvl-${getUsageLevel(primaryDisk.usage_percent)}`
                    : ""
                }`}
              >
                {isOnline && primaryDisk
                  ? `${primaryDisk.usage_percent.toFixed(0)}%`
                  : "--"}
              </span>
            </div>
            <div className="bar-track">
              <div
                className="bar-fill"
                style={{
                  width: `${
                    isOnline && primaryDisk
                      ? Math.min(100, primaryDisk.usage_percent)
                      : 0
                  }%`,
                  backgroundColor: primaryDisk
                    ? getUsageColor(primaryDisk.usage_percent, "#60a5fa")
                    : "transparent",
                }}
              />
            </div>
            {!compact && (
              <div className="metric-foot">
                <span>
                  {isOnline && primaryDisk
                    ? `${primaryDisk.mount} (${disks.length}区)`
                    : "--"}
                </span>
                {isOnline && snapshot && (
                  <span title="磁盘读写速率">
                    R {formatSpeed(snapshot.disk_io.read_bytes_per_sec)}
                  </span>
                )}
              </div>
            )}
          </div>

          {/* Network */}
          <div className="metric-cell metric-net">
            <div className="metric-head">
              <span className="metric-label">
                <Network size={12} /> 网络
              </span>
              {!compact && isOnline && history.length >= 2 && (
                <Sparkline
                  values={netRxSeries}
                  secondaryValues={netTxSeries}
                  color="#38bdf8"
                  secondaryColor="#2dd4bf"
                  width={56}
                  height={16}
                  fill={false}
                />
              )}
            </div>
            <div className="net-speeds">
              <div className="net-row net-rx" title="下行速率 (RX)">
                <ArrowDown size={11} />
                <span>
                  {isOnline && snapshot
                    ? formatSpeed(snapshot.network.total_rx_bytes_per_sec)
                    : "--"}
                </span>
              </div>
              <div className="net-row net-tx" title="上行速率 (TX)">
                <ArrowUp size={11} />
                <span>
                  {isOnline && snapshot
                    ? formatSpeed(snapshot.network.total_tx_bytes_per_sec)
                    : "--"}
                </span>
              </div>
            </div>
          </div>
        </div>

        {/* Action buttons & Expand Chevron */}
        <div
          className="col-actions"
          onClick={(e) => e.stopPropagation()}
        >
          {!isDemo && (
            <>
              <button
                className="icon-btn"
                title={server.enabled ? "暂停监控此服务器" : "恢复监控此服务器"}
                onClick={onToggleEnabled}
              >
                {server.enabled ? <Pause size={14} /> : <Play size={14} />}
              </button>
              <button
                className="icon-btn"
                title="编辑服务器配置"
                onClick={onEdit}
              >
                <Edit3 size={14} />
              </button>
              {confirmDelete ? (
                <button
                  className="btn-confirm-del"
                  onClick={() => {
                    setConfirmDelete(false);
                    onDelete();
                  }}
                  onMouseLeave={() => setConfirmDelete(false)}
                >
                  确认删除
                </button>
              ) : (
                <button
                  className="icon-btn icon-btn-danger"
                  title="删除服务器"
                  onClick={() => setConfirmDelete(true)}
                >
                  <Trash2 size={14} />
                </button>
              )}
            </>
          )}
          <button
            className={`icon-btn chevron-btn ${expanded ? "open" : ""}`}
            title={expanded ? "收起详情" : "下拉展开更多信息"}
            onClick={onToggleExpand}
          >
            {expanded ? <ChevronUp size={16} /> : <ChevronDown size={16} />}
          </button>
        </div>
      </div>

      {/* Collapsible Dropdown Detail Drawer */}
      {expanded && (
        <div className="server-details">
          {/* System Meta Bar */}
          <div className="detail-meta-bar">
            <div className="meta-item">
              <span className="meta-k">主机名</span>
              <span className="meta-v">{snapshot?.system.hostname || "--"}</span>
            </div>
            <div className="meta-item">
              <span className="meta-k">系统</span>
              <span className="meta-v">{snapshot?.system.os_name || "--"}</span>
            </div>
            <div className="meta-item">
              <span className="meta-k">内核/架构</span>
              <span className="meta-v">
                {snapshot?.system.kernel || "--"}{" "}
                {snapshot?.system.arch ? `(${snapshot.system.arch})` : ""}
              </span>
            </div>
            <div className="meta-item meta-wide">
              <span className="meta-k">处理器</span>
              <span className="meta-v">
                {snapshot?.system.cpu_model || "--"}
                {snapshot?.system.cpu_cores
                  ? ` · ${snapshot.system.cpu_cores} 线程`
                  : ""}
              </span>
            </div>
            {snapshot?.cpu.load_1 !== null && snapshot?.cpu.load_1 !== undefined && (
              <div className="meta-item">
                <span className="meta-k">平均负载 (1/5/15m)</span>
                <span className="meta-v mono">
                  {snapshot.cpu.load_1.toFixed(2)} /{" "}
                  {(snapshot.cpu.load_5 ?? 0).toFixed(2)} /{" "}
                  {(snapshot.cpu.load_15 ?? 0).toFixed(2)}
                </span>
              </div>
            )}
            <div className="meta-item">
              <span className="meta-k">Swap / 页面文件</span>
              <span className="meta-v mono">
                {snapshot && snapshot.memory.swap_total_bytes > 0
                  ? `${formatBytes(snapshot.memory.swap_used_bytes)} / ${formatBytes(
                      snapshot.memory.swap_total_bytes
                    )} (${snapshot.memory.swap_percent.toFixed(0)}%)`
                  : "未启用"}
              </span>
            </div>
            <div className="meta-item">
              <span className="meta-k">更新于</span>
              <span className="meta-v mono">
                {formatAgo(snapshot?.collected_at_ms ?? 0, nowMs)}
              </span>
            </div>
            {!isDemo && (canMoveUp || canMoveDown) && (
              <div className="meta-order-btns">
                <button
                  className="mini-order-btn"
                  disabled={!canMoveUp}
                  onClick={() => onMove(-1)}
                  title="上移排序"
                >
                  ↑ 上移
                </button>
                <button
                  className="mini-order-btn"
                  disabled={!canMoveDown}
                  onClick={() => onMove(1)}
                  title="下移排序"
                >
                  ↓ 下移
                </button>
              </div>
            )}
          </div>

          {status === "error" && snapshot?.status_message && (
            <div className="detail-error-box">
              <strong>连接诊断：</strong> {snapshot.status_message}
            </div>
          )}

          {/* Trend Sparkline Cards */}
          {history.length >= 2 && (
            <div className="detail-charts-grid">
              <div className="chart-box">
                <div className="chart-box-head">
                  <span>
                    <Activity size={12} /> CPU &amp; 内存趋势
                  </span>
                  <span className="chart-legend">
                    <i style={{ background: "#38bdf8" }} /> CPU {cpuPct.toFixed(1)}%
                    <i style={{ background: "#10b981", marginLeft: 8 }} /> 内存{" "}
                    {memPct.toFixed(1)}%
                  </span>
                </div>
                <Sparkline
                  values={cpuSeries}
                  secondaryValues={memSeries}
                  maxVal={100}
                  color="#38bdf8"
                  secondaryColor="#10b981"
                  width={260}
                  height={48}
                />
                <div className="chart-sub-row">
                  <span>用户 {snapshot?.cpu.user_percent.toFixed(1)}%</span>
                  <span>内核 {snapshot?.cpu.system_percent.toFixed(1)}%</span>
                  {detectedOs === "linux" && (
                    <span>IO等待 {snapshot?.cpu.iowait_percent.toFixed(1)}%</span>
                  )}
                </div>
              </div>

              <div className="chart-box">
                <div className="chart-box-head">
                  <span>
                    <Network size={12} /> 网络吞吐趋势
                  </span>
                  <span className="chart-legend">
                    <i style={{ background: "#38bdf8" }} /> ↓{" "}
                    {formatSpeed(snapshot?.network.total_rx_bytes_per_sec ?? 0)}
                    <i style={{ background: "#2dd4bf", marginLeft: 8 }} /> ↑{" "}
                    {formatSpeed(snapshot?.network.total_tx_bytes_per_sec ?? 0)}
                  </span>
                </div>
                <Sparkline
                  values={netRxSeries}
                  secondaryValues={netTxSeries}
                  color="#38bdf8"
                  secondaryColor="#2dd4bf"
                  width={260}
                  height={48}
                />
                <div className="chart-sub-row">
                  <span>活跃网卡 {snapshot?.network.interfaces.length ?? 0} 个</span>
                  <span>最近 {history.length} 次采样</span>
                </div>
              </div>

              <div className="chart-box">
                <div className="chart-box-head">
                  <span>
                    <HardDrive size={12} /> 磁盘读写 I/O
                  </span>
                  <span className="chart-legend">
                    <i style={{ background: "#60a5fa" }} /> 读{" "}
                    {formatSpeed(snapshot?.disk_io.read_bytes_per_sec ?? 0)}
                    <i style={{ background: "#f59e0b", marginLeft: 8 }} /> 写{" "}
                    {formatSpeed(snapshot?.disk_io.write_bytes_per_sec ?? 0)}
                  </span>
                </div>
                <Sparkline
                  values={diskRSeries}
                  secondaryValues={diskWSeries}
                  color="#60a5fa"
                  secondaryColor="#f59e0b"
                  width={260}
                  height={48}
                />
                <div className="chart-sub-row">
                  <span>挂载分区 {disks.length} 个</span>
                </div>
              </div>

              {hasGpu && primaryGpu && (
                <div className="chart-box">
                  <div className="chart-box-head">
                    <span>
                      <Layers size={12} /> GPU 峰值占用趋势
                    </span>
                    <span className="chart-legend">
                      <i style={{ background: "#a78bfa" }} />{" "}
                      {primaryGpu.util_percent.toFixed(0)}%
                    </span>
                  </div>
                  <Sparkline
                    values={gpuSeries}
                    maxVal={100}
                    color="#a78bfa"
                    width={260}
                    height={48}
                  />
                  <div className="chart-sub-row">
                    <span>共 {gpus.length} 张 GPU</span>
                    <span>
                      显存 {formatVramPair(primaryGpu.mem_used_mb, primaryGpu.mem_total_mb)}
                    </span>
                  </div>
                </div>
              )}
            </div>
          )}

          {/* GPU Cards Section */}
          {hasGpu && (
            <div className="detail-section">
              <div className="detail-section-title">
                <Layers size={13} /> GPU 详情 ({gpus.length})
              </div>
              <div className="gpu-grid">
                {gpus.map((gpu) => (
                  <div className="gpu-item-card" key={gpu.index}>
                    <div className="gpu-item-head">
                      <span className="gpu-title">
                        <span className="gpu-idx">GPU {gpu.index}</span>
                        {gpu.name}
                      </span>
                      <span className="gpu-badges">
                        {gpu.temp_c !== null && (
                          <span className="gpu-pill">
                            <Thermometer size={11} /> {Math.round(gpu.temp_c)}°C
                          </span>
                        )}
                        {gpu.power_w !== null && (
                          <span className="gpu-pill">
                            <Zap size={11} /> {gpu.power_w.toFixed(0)}W
                            {gpu.power_limit_w
                              ? ` / ${gpu.power_limit_w.toFixed(0)}W`
                              : ""}
                          </span>
                        )}
                      </span>
                    </div>
                    <div className="gpu-bars">
                      <div className="gpu-bar-row">
                        <span>核心占用</span>
                        <div className="bar-track bar-tall">
                          <div
                            className="bar-fill"
                            style={{
                              width: `${Math.min(100, gpu.util_percent)}%`,
                              backgroundColor: getUsageColor(
                                gpu.util_percent,
                                "#a78bfa"
                              ),
                            }}
                          />
                        </div>
                        <span className="mono-num">
                          {gpu.util_percent.toFixed(0)}%
                        </span>
                      </div>
                      <div className="gpu-bar-row">
                        <span>显存使用</span>
                        <div className="bar-track bar-tall">
                          <div
                            className="bar-fill"
                            style={{
                              width: `${Math.min(100, gpu.mem_percent)}%`,
                              backgroundColor: getUsageColor(
                                gpu.mem_percent,
                                "#38bdf8"
                              ),
                            }}
                          />
                        </div>
                        <span className="mono-num">
                          {formatVramPair(gpu.mem_used_mb, gpu.mem_total_mb)} (
                          {gpu.mem_percent.toFixed(0)}%)
                        </span>
                      </div>
                    </div>
                  </div>
                ))}
              </div>
            </div>
          )}

          {/* Disks & Network Tables */}
          <div className="detail-two-col">
            <div className="detail-section">
              <div className="detail-section-title">
                <HardDrive size={13} /> 磁盘分区 ({disks.length})
              </div>
              {disks.length === 0 ? (
                <div className="detail-empty">暂无磁盘数据</div>
              ) : (
                <div className="disk-list">
                  {disks.map((d) => (
                    <div className="disk-row" key={`${d.mount}-${d.device}`}>
                      <div className="disk-row-top">
                        <span className="disk-mount" title={d.device}>
                          {d.mount}
                          {d.fs_type && (
                            <span className="disk-fs">{d.fs_type}</span>
                          )}
                        </span>
                        <span className="mono-num">
                          {formatBytes(d.used_bytes)} / {formatBytes(d.total_bytes)}{" "}
                          <strong className={`lvl-${getUsageLevel(d.usage_percent)}`}>
                            ({d.usage_percent.toFixed(1)}%)
                          </strong>
                        </span>
                      </div>
                      <div className="bar-track">
                        <div
                          className="bar-fill"
                          style={{
                            width: `${Math.min(100, d.usage_percent)}%`,
                            backgroundColor: getUsageColor(
                              d.usage_percent,
                              "#60a5fa"
                            ),
                          }}
                        />
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>

            <div className="detail-section">
              <div className="detail-section-title">
                <Network size={13} /> 网络接口 (
                {snapshot?.network.interfaces.length ?? 0})
              </div>
              {!snapshot || snapshot.network.interfaces.length === 0 ? (
                <div className="detail-empty">暂无活跃网卡数据</div>
              ) : (
                <table className="nic-table">
                  <thead>
                    <tr>
                      <th>网卡</th>
                      <th>下行 ↓</th>
                      <th>上行 ↑</th>
                      <th>累计收 / 发</th>
                    </tr>
                  </thead>
                  <tbody>
                    {snapshot.network.interfaces.slice(0, 8).map((ni) => (
                      <tr key={ni.name}>
                        <td className="nic-name" title={ni.name}>
                          {ni.name}
                        </td>
                        <td className="mono-num net-rx">
                          {formatSpeed(ni.rx_bytes_per_sec)}
                        </td>
                        <td className="mono-num net-tx">
                          {formatSpeed(ni.tx_bytes_per_sec)}
                        </td>
                        <td className="mono-muted">
                          {formatBytes(ni.rx_total_bytes)} /{" "}
                          {formatBytes(ni.tx_total_bytes)}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
