import React, { useCallback, useEffect, useMemo, useState } from "react";
import {
  Activity,
  ArrowDownToLine,
  ChevronsDownUp,
  ChevronsUpDown,
  FileCode,
  Layers,
  LayoutList,
  PanelBottomClose,
  Pin,
  PinOff,
  Plus,
  RefreshCw,
  Search,
  Server,
  ShieldCheck,
  Sparkles,
  Timer,
} from "lucide-react";
import {
  deleteServer,
  getAllSnapshots,
  getAppConfig,
  getConfigPath,
  hideToTray,
  isTauriRuntime,
  onMetricsUpdate,
  onSettingsUpdated,
  refreshAllNow,
  reorderServers,
  saveServer,
  toggleServer,
  updateSettings,
} from "./api";
import {
  createInitialDemoSnapshots,
  DEMO_SERVERS,
  stepDemoSnapshots,
} from "./components/DemoData";
import { ServerCard } from "./components/ServerCard";
import { ServerModal } from "./components/ServerModal";
import { SshImportModal } from "./components/SshImportModal";
import type {
  AppSettings,
  ServerConfigInput,
  ServerConfigView,
  ServerMetricsSnapshot,
} from "./types";
import { formatSpeed } from "./utils/format";

const DEFAULT_SETTINGS: AppSettings = {
  poll_interval_secs: 5,
  default_expanded: false,
  always_on_top: false,
  compact_mode: false,
  minimize_to_tray: true,
};

export const App: React.FC = () => {
  const inTauri = useMemo(() => isTauriRuntime(), []);
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [servers, setServers] = useState<ServerConfigView[]>([]);
  const [snapshots, setSnapshots] = useState<
    Record<string, ServerMetricsSnapshot>
  >({});
  const [demoMode, setDemoMode] = useState(!inTauri);
  const [demoSnapshots, setDemoSnapshots] = useState<
    Record<string, ServerMetricsSnapshot>
  >(() => createInitialDemoSnapshots());

  const [expandedIds, setExpandedIds] = useState<Set<string>>(
    () => new Set(!inTauri ? ["demo-gpu-01"] : [])
  );
  const [search, setSearch] = useState("");
  const [selectedGroup, setSelectedGroup] = useState<string>("__ALL__");
  const [statusFilter, setStatusFilter] = useState<string>("all");
  const [nowMs, setNowMs] = useState(() => Date.now());
  const [configPath, setConfigPath] = useState<string>("");
  const [refreshing, setRefreshing] = useState(false);

  // Modals
  const [modalOpen, setModalOpen] = useState(false);
  const [editingServer, setEditingServer] = useState<ServerConfigView | null>(
    null
  );
  const [importOpen, setImportOpen] = useState(false);

  // Load config & snapshots on mount
  useEffect(() => {
    if (!inTauri) return;

    let unlistenMetrics: (() => void) | null = null;
    let unlistenSettings: (() => void) | null = null;
    (async () => {
      try {
        const [cfg, snaps, path] = await Promise.all([
          getAppConfig(),
          getAllSnapshots(),
          getConfigPath().catch(() => ""),
        ]);
        setSettings(cfg.settings);
        setServers(cfg.servers);
        setConfigPath(path);
        const snapMap: Record<string, ServerMetricsSnapshot> = {};
        for (const s of snaps) {
          snapMap[s.server_id] = s;
        }
        setSnapshots(snapMap);
        if (cfg.settings.default_expanded) {
          setExpandedIds(new Set(cfg.servers.map((s) => s.id)));
        }
      } catch (e) {
        console.error("Failed to initialize:", e);
      }
      unlistenMetrics = await onMetricsUpdate((snap) => {
        setSnapshots((prev) => ({ ...prev, [snap.server_id]: snap }));
      });
      unlistenSettings = await onSettingsUpdated((nextSettings) => {
        setSettings(nextSettings);
      });
    })();

    return () => {
      if (unlistenMetrics) unlistenMetrics();
      if (unlistenSettings) unlistenSettings();
    };
  }, [inTauri]);

  // 1s clock for "updated Xs ago"
  useEffect(() => {
    const id = window.setInterval(() => setNowMs(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, []);

  // Demo mode live ticker
  useEffect(() => {
    if (!demoMode) return;
    const ms = Math.max(3, settings.poll_interval_secs) * 1000;
    const id = window.setInterval(() => {
      setDemoSnapshots((prev) =>
        stepDemoSnapshots(prev, settings.poll_interval_secs)
      );
    }, ms);
    return () => window.clearInterval(id);
  }, [demoMode, settings.poll_interval_secs]);

  const activeServers = demoMode ? DEMO_SERVERS : servers;
  const activeSnapshots = demoMode ? demoSnapshots : snapshots;

  const groups = useMemo(() => {
    const set = new Set<string>();
    for (const s of activeServers) {
      if (s.group) set.add(s.group);
    }
    return Array.from(set).sort();
  }, [activeServers]);

  const filteredServers = useMemo(() => {
    const q = search.trim().toLowerCase();
    return activeServers.filter((srv) => {
      if (selectedGroup !== "__ALL__" && srv.group !== selectedGroup) {
        return false;
      }
      const snap = activeSnapshots[srv.id];
      const st = snap?.status ?? (srv.enabled ? "connecting" : "paused");
      if (statusFilter === "online" && st !== "online") return false;
      if (statusFilter === "issue" && st !== "error" && st !== "reconnecting") {
        return false;
      }
      if (!q) return true;
      const hay = [
        srv.name,
        srv.host,
        srv.username,
        srv.group,
        snap?.system.hostname ?? "",
        snap?.system.os_name ?? "",
      ]
        .join(" ")
        .toLowerCase();
      return hay.includes(q);
    });
  }, [activeServers, activeSnapshots, search, selectedGroup, statusFilter]);

  // Cluster aggregate stats
  const clusterStats = useMemo(() => {
    let online = 0;
    let totalCpu = 0;
    let totalGpuCount = 0;
    let totalRx = 0;
    let totalTx = 0;
    for (const srv of activeServers) {
      const snap = activeSnapshots[srv.id];
      if (snap?.status === "online") {
        online++;
        totalCpu += snap.cpu.usage_percent;
        totalGpuCount += snap.gpus.length;
        totalRx += snap.network.total_rx_bytes_per_sec;
        totalTx += snap.network.total_tx_bytes_per_sec;
      }
    }
    return {
      total: activeServers.length,
      online,
      avgCpu: online > 0 ? totalCpu / online : 0,
      totalGpuCount,
      totalRx,
      totalTx,
    };
  }, [activeServers, activeSnapshots]);

  const persistSettings = useCallback(
    async (patch: Partial<AppSettings>) => {
      const next = { ...settings, ...patch };
      setSettings(next);
      if (inTauri) {
        try {
          const saved = await updateSettings(next);
          setSettings(saved);
        } catch (e) {
          console.error("Failed to save settings:", e);
        }
      }
    },
    [settings, inTauri]
  );

  const handleSaveServer = async (input: ServerConfigInput) => {
    if (!inTauri) return;
    const cfg = await saveServer(input);
    setServers(cfg.servers);
    setDemoMode(false);
  };

  const handleBatchImport = async (inputs: ServerConfigInput[]) => {
    if (!inTauri) return;
    let latest: ServerConfigView[] = servers;
    for (const item of inputs) {
      const cfg = await saveServer(item);
      latest = cfg.servers;
    }
    setServers(latest);
    setDemoMode(false);
  };

  const handleDeleteServer = async (id: string) => {
    if (!inTauri) return;
    const cfg = await deleteServer(id);
    setServers(cfg.servers);
    setSnapshots((prev) => {
      const next = { ...prev };
      delete next[id];
      return next;
    });
  };

  const handleToggleEnabled = async (srv: ServerConfigView) => {
    if (!inTauri) return;
    const cfg = await toggleServer(srv.id, !srv.enabled);
    setServers(cfg.servers);
  };

  const handleMoveServer = async (id: string, dir: -1 | 1) => {
    if (!inTauri) return;
    const idx = servers.findIndex((s) => s.id === id);
    const target = idx + dir;
    if (idx < 0 || target < 0 || target >= servers.length) return;
    const next = [...servers];
    const [item] = next.splice(idx, 1);
    next.splice(target, 0, item);
    setServers(next);
    const cfg = await reorderServers(next.map((s) => s.id));
    setServers(cfg.servers);
  };

  const handleRefreshNow = async () => {
    setRefreshing(true);
    try {
      if (demoMode) {
        setDemoSnapshots((prev) =>
          stepDemoSnapshots(prev, settings.poll_interval_secs)
        );
      } else if (inTauri) {
        await refreshAllNow();
      }
    } finally {
      window.setTimeout(() => setRefreshing(false), 450);
    }
  };

  const toggleExpand = (id: string) => {
    setExpandedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const allExpanded =
    filteredServers.length > 0 &&
    filteredServers.every((s) => expandedIds.has(s.id));

  const toggleExpandAll = () => {
    if (allExpanded) {
      setExpandedIds(new Set());
    } else {
      setExpandedIds(new Set(filteredServers.map((s) => s.id)));
    }
  };

  const existingHostKeys = useMemo(
    () =>
      new Set(servers.map((s) => `${s.username}@${s.host}:${s.port}`)),
    [servers]
  );

  return (
    <div className="app-shell">
      {/* Top Sticky Header */}
      <header className="top-header">
        <div className="header-row-1">
          <div className="brand">
            <div className="brand-icon">
              <Activity size={18} />
            </div>
            <div>
              <h1>ServerMonitor</h1>
              <span className="brand-sub">
                超轻量 SSH 持久通道监控 · Linux &amp; Windows
              </span>
            </div>
          </div>

          {/* Cluster KPI Pills */}
          <div className="cluster-kpis">
            <div className="kpi-pill">
              <span className="kpi-k">在线节点</span>
              <span className="kpi-v">
                <strong className="kpi-ok">{clusterStats.online}</strong> /{" "}
                {clusterStats.total}
              </span>
            </div>
            <div className="kpi-pill">
              <span className="kpi-k">平均 CPU</span>
              <span className="kpi-v">{clusterStats.avgCpu.toFixed(1)}%</span>
            </div>
            {clusterStats.totalGpuCount > 0 && (
              <div className="kpi-pill">
                <span className="kpi-k">
                  <Layers size={11} /> GPU
                </span>
                <span className="kpi-v kpi-gpu">
                  {clusterStats.totalGpuCount} 张
                </span>
              </div>
            )}
            <div className="kpi-pill">
              <span className="kpi-k">集群网络</span>
              <span className="kpi-v">
                <span className="net-rx">↓{formatSpeed(clusterStats.totalRx)}</span>
                <span className="dot-sep"> </span>
                <span className="net-tx">↑{formatSpeed(clusterStats.totalTx)}</span>
              </span>
            </div>
          </div>

          {/* Primary Actions */}
          <div className="header-actions">
            {inTauri && (
              <button
                className="btn-secondary"
                onClick={() => setImportOpen(true)}
                title="从 ~/.ssh/config 批量导入"
              >
                <FileCode size={14} />
                <span>导入 SSH 配置</span>
              </button>
            )}
            <button
              className="btn-primary"
              onClick={() => {
                setEditingServer(null);
                setModalOpen(true);
              }}
            >
              <Plus size={15} />
              <span>添加服务器</span>
            </button>
          </div>
        </div>

        {/* Toolbar Row 2: Search, Group Filters, Refresh Interval & View Controls */}
        <div className="header-row-2">
          <div className="toolbar-left">
            <div className="search-box">
              <Search size={14} />
              <input
                type="text"
                placeholder="搜索名称 / IP / 主机名 / 分组..."
                value={search}
                onChange={(e) => setSearch(e.target.value)}
              />
            </div>

            {groups.length > 0 && (
              <div className="group-tabs">
                <button
                  className={selectedGroup === "__ALL__" ? "active" : ""}
                  onClick={() => setSelectedGroup("__ALL__")}
                >
                  全部 ({activeServers.length})
                </button>
                {groups.map((g) => (
                  <button
                    key={g}
                    className={selectedGroup === g ? "active" : ""}
                    onClick={() => setSelectedGroup(g)}
                  >
                    {g}
                  </button>
                ))}
              </div>
            )}

            <select
              className="status-select"
              value={statusFilter}
              onChange={(e) => setStatusFilter(e.target.value)}
              aria-label="按状态筛选"
            >
              <option value="all">全部状态</option>
              <option value="online">仅在线</option>
              <option value="issue">仅异常</option>
            </select>
          </div>

          <div className="toolbar-right">
            {/* Refresh Interval 5-10s quick selector */}
            <div className="interval-box" title="数据更新间隔（秒）">
              <Timer size={13} />
              <span>刷新</span>
              {[5, 7, 10].map((sec) => (
                <button
                  key={sec}
                  className={settings.poll_interval_secs === sec ? "active" : ""}
                  onClick={() => persistSettings({ poll_interval_secs: sec })}
                >
                  {sec}s
                </button>
              ))}
              <select
                value={settings.poll_interval_secs}
                onChange={(e) =>
                  persistSettings({
                    poll_interval_secs: parseInt(e.target.value, 10) || 5,
                  })
                }
                aria-label="自定义刷新间隔"
              >
                {[3, 5, 6, 7, 8, 10, 15, 30, 60].map((sec) => (
                  <option key={sec} value={sec}>
                    {sec}秒
                  </option>
                ))}
              </select>
            </div>

            <button
              className="tool-btn"
              onClick={handleRefreshNow}
              title="立即刷新所有服务器"
            >
              <RefreshCw size={14} className={refreshing ? "spin" : ""} />
            </button>

            <button
              className="tool-btn"
              onClick={toggleExpandAll}
              title={allExpanded ? "收起全部详情" : "展开全部详情"}
            >
              {allExpanded ? (
                <ChevronsDownUp size={14} />
              ) : (
                <ChevronsUpDown size={14} />
              )}
            </button>

            <button
              className={`tool-btn ${settings.compact_mode ? "active" : ""}`}
              onClick={() =>
                persistSettings({ compact_mode: !settings.compact_mode })
              }
              title={settings.compact_mode ? "切换标准视图" : "切换紧凑视图（容纳更多服务器）"}
            >
              <LayoutList size={14} />
            </button>

            {inTauri && (
              <>
                <button
                  className={`tool-btn ${settings.always_on_top ? "active" : ""}`}
                  onClick={() =>
                    persistSettings({ always_on_top: !settings.always_on_top })
                  }
                  title={settings.always_on_top ? "取消窗口置顶" : "窗口置顶"}
                >
                  {settings.always_on_top ? <Pin size={14} /> : <PinOff size={14} />}
                </button>
                <button
                  className={`tool-btn ${
                    settings.minimize_to_tray ? "active" : ""
                  }`}
                  onClick={() =>
                    persistSettings({
                      minimize_to_tray: !settings.minimize_to_tray,
                    })
                  }
                  title={
                    settings.minimize_to_tray
                      ? "关闭/最小化时隐藏到系统托盘：已开启（点击切换）"
                      : "关闭/最小化时隐藏到系统托盘：已关闭（点击切换）"
                  }
                >
                  <PanelBottomClose size={14} />
                </button>
                <button
                  className="tool-btn"
                  onClick={() => hideToTray().catch(() => {})}
                  title="立即最小化到系统托盘"
                >
                  <ArrowDownToLine size={14} />
                </button>
              </>
            )}

            <button
              className={`tool-btn demo-toggle ${demoMode ? "active" : ""}`}
              onClick={() => {
                setDemoMode((v) => !v);
                if (!demoMode) {
                  setExpandedIds(new Set(["demo-gpu-01"]));
                }
              }}
              title="切换示例数据预览（不影响已保存的真实服务器）"
            >
              <Sparkles size={13} />
              <span>{demoMode ? "退出演示" : "演示"}</span>
            </button>
          </div>
        </div>
      </header>

      {demoMode && (
        <div className="demo-banner">
          <span>
            <Sparkles size={14} /> 当前处于<strong>示例预览模式</strong>
            （展示 5 台模拟 Linux / Windows / GPU 服务器）。点击右侧「添加服务器」或「导入 SSH 配置」即可接入您的真实服务器。
          </span>
          {inTauri && (
            <button className="btn-ghost btn-xs" onClick={() => setDemoMode(false)}>
              退出预览
            </button>
          )}
        </div>
      )}

      {/* Main Scrollable Server Viewport (垂直下拉条展示更多服务器) */}
      <main className="server-scroll-viewport">
        {activeServers.length === 0 ? (
          <div className="empty-state">
            <div className="empty-icon">
              <Server size={36} />
            </div>
            <h2>还没有添加远程服务器</h2>
            <p>
              通过单一持久 SSH 通道读取系统底层指标，无需在远程服务器安装任何
              Agent，极大降低 CPU 与内存占用。支持 Linux 与 Windows (OpenSSH)
              服务器，自动识别 NVIDIA / AMD GPU。
            </p>
            <div className="empty-actions">
              <button
                className="btn-primary"
                onClick={() => {
                  setEditingServer(null);
                  setModalOpen(true);
                }}
              >
                <Plus size={15} /> 添加第一台服务器
              </button>
              {inTauri && (
                <button
                  className="btn-secondary"
                  onClick={() => setImportOpen(true)}
                >
                  <FileCode size={15} /> 从 ~/.ssh/config 导入
                </button>
              )}
              <button
                className="btn-ghost"
                onClick={() => {
                  setDemoMode(true);
                  setExpandedIds(new Set(["demo-gpu-01"]));
                }}
              >
                <Sparkles size={15} /> 体验演示数据
              </button>
            </div>
          </div>
        ) : filteredServers.length === 0 ? (
          <div className="empty-state empty-filtered">
            <p>没有匹配当前筛选条件的服务器。</p>
            <button
              className="btn-secondary"
              onClick={() => {
                setSearch("");
                setSelectedGroup("__ALL__");
                setStatusFilter("all");
              }}
            >
              清除筛选条件
            </button>
          </div>
        ) : (
          <div className="server-list">
            {filteredServers.map((srv, idx) => (
              <ServerCard
                key={srv.id}
                server={srv}
                snapshot={activeSnapshots[srv.id]}
                expanded={expandedIds.has(srv.id)}
                compact={settings.compact_mode}
                nowMs={nowMs}
                isDemo={demoMode}
                canMoveUp={!demoMode && selectedGroup === "__ALL__" && !search && idx > 0}
                canMoveDown={
                  !demoMode &&
                  selectedGroup === "__ALL__" &&
                  !search &&
                  idx < filteredServers.length - 1
                }
                onToggleExpand={() => toggleExpand(srv.id)}
                onToggleEnabled={() => handleToggleEnabled(srv)}
                onEdit={() => {
                  setEditingServer(srv);
                  setModalOpen(true);
                }}
                onDelete={() => handleDeleteServer(srv.id)}
                onMove={(dir) => handleMoveServer(srv.id, dir)}
              />
            ))}
          </div>
        )}
      </main>

      {/* Bottom Footer Status Bar */}
      <footer className="status-footer">
        <div className="footer-left">
          <span className="footer-item">
            <ShieldCheck size={12} /> 凭证经本机 Windows DPAPI 加密存储
          </span>
          <span className="dot-sep">·</span>
          <span className="footer-item">
            持久单连接 SSH 通道（零 Agent · 极低远程开销）
          </span>
        </div>
        <div className="footer-right">
          {configPath && (
            <span className="footer-path" title={configPath}>
              配置: {configPath}
            </span>
          )}
          <span className="footer-item">
            每 {settings.poll_interval_secs} 秒自动更新 · 共 {filteredServers.length}{" "}
            台显示中
          </span>
        </div>
      </footer>

      {/* Modals */}
      <ServerModal
        open={modalOpen}
        editing={editingServer}
        existingGroups={groups}
        onClose={() => setModalOpen(false)}
        onSave={handleSaveServer}
      />

      <SshImportModal
        open={importOpen}
        existingHosts={existingHostKeys}
        onClose={() => setImportOpen(false)}
        onImport={handleBatchImport}
      />
    </div>
  );
};
