import type { ServerConfigView, ServerMetricsSnapshot, HistoryPoint } from "../types";

export const DEMO_SERVERS: ServerConfigView[] = [
  {
    id: "demo-gpu-01",
    name: "AI-Train-GPU01",
    group: "算力集群",
    host: "198.51.100.11",
    port: 22,
    username: "ubuntu",
    auth_type: "private_key",
    has_password: false,
    private_key_path: "~/.ssh/id_ed25519",
    has_passphrase: false,
    os_hint: "linux",
    enabled: true,
    jump_host: null,
    order: 0,
  },
  {
    id: "demo-web-02",
    name: "Prod-API-Gateway",
    group: "生产环境",
    host: "198.51.100.22",
    port: 2222,
    username: "deploy",
    auth_type: "private_key",
    has_password: false,
    private_key_path: "~/.ssh/id_rsa",
    has_passphrase: false,
    os_hint: "linux",
    enabled: true,
    jump_host: {
      host: "bastion.example.com",
      port: 22,
      username: "jump",
      auth_type: "private_key",
      has_password: false,
      private_key_path: "~/.ssh/id_ed25519",
      has_passphrase: false,
    },
    order: 1,
  },
  {
    id: "demo-win-03",
    name: "Win11-Edge-VM",
    group: "Windows 节点",
    host: "192.0.2.50",
    port: 22,
    username: "Administrator",
    auth_type: "password",
    has_password: true,
    private_key_path: null,
    has_passphrase: false,
    os_hint: "windows",
    enabled: true,
    jump_host: null,
    order: 2,
  },
  {
    id: "demo-nas-04",
    name: "Storage-NAS-04",
    group: "存储节点",
    host: "203.0.113.18",
    port: 22,
    username: "root",
    auth_type: "private_key",
    has_password: false,
    private_key_path: "~/.ssh/id_ed25519",
    has_passphrase: false,
    os_hint: "linux",
    enabled: true,
    jump_host: null,
    order: 3,
  },
  {
    id: "demo-win-gpu-05",
    name: "WinServer-Render05",
    group: "Windows 节点",
    host: "192.0.2.88",
    port: 22,
    username: "render",
    auth_type: "private_key",
    has_password: false,
    private_key_path: "~/.ssh/id_ed25519",
    has_passphrase: false,
    os_hint: "windows",
    enabled: true,
    jump_host: null,
    order: 4,
  },
];

function jitter(base: number, amp: number, min = 0, max = 100): number {
  const v = base + (Math.random() - 0.5) * 2 * amp;
  return Math.round(Math.max(min, Math.min(max, v)) * 10) / 10;
}

function makeHistory(
  cpuBase: number,
  memBase: number,
  gpuBase: number | null,
  rxBase: number,
  txBase: number,
  rBase: number,
  wBase: number
): HistoryPoint[] {
  const now = Date.now();
  const pts: HistoryPoint[] = [];
  for (let i = 24; i >= 0; i--) {
    pts.push({
      ts_ms: now - i * 5000,
      cpu_pct: jitter(cpuBase, 8),
      mem_pct: jitter(memBase, 2.5),
      gpu_pct: gpuBase !== null ? jitter(gpuBase, 9) : null,
      net_rx_bps: Math.max(0, jitter(rxBase, rxBase * 0.45, 0, 1e10)),
      net_tx_bps: Math.max(0, jitter(txBase, txBase * 0.45, 0, 1e10)),
      disk_read_bps: Math.max(0, jitter(rBase, rBase * 0.5, 0, 1e10)),
      disk_write_bps: Math.max(0, jitter(wBase, wBase * 0.5, 0, 1e10)),
    });
  }
  return pts;
}

export function createInitialDemoSnapshots(): Record<string, ServerMetricsSnapshot> {
  const now = Date.now();
  return {
    "demo-gpu-01": {
      server_id: "demo-gpu-01",
      status: "online",
      status_message: null,
      detected_os: "linux",
      collected_at_ms: now,
      latency_ms: 14,
      system: {
        hostname: "ai-train-gpu01",
        os_name: "Ubuntu 24.04.1 LTS",
        kernel: "6.8.0-49-generic",
        arch: "x86_64",
        cpu_model: "AMD EPYC 7543P 32-Core Processor",
        cpu_cores: 64,
        uptime_secs: 18 * 86400 + 7 * 3600 + 1420,
      },
      cpu: {
        usage_percent: 42.6,
        user_percent: 36.1,
        system_percent: 5.8,
        iowait_percent: 0.7,
        load_1: 18.42,
        load_5: 16.9,
        load_15: 15.1,
      },
      memory: {
        total_bytes: 256 * 1024 ** 3,
        used_bytes: 168 * 1024 ** 3,
        available_bytes: 88 * 1024 ** 3,
        usage_percent: 65.6,
        swap_total_bytes: 16 * 1024 ** 3,
        swap_used_bytes: 1.2 * 1024 ** 3,
        swap_percent: 7.5,
      },
      gpus: [
        {
          index: 0,
          name: "NVIDIA GeForce RTX 4090",
          vendor: "NVIDIA",
          util_percent: 88.0,
          mem_used_mb: 19456,
          mem_total_mb: 24564,
          mem_percent: 79.2,
          temp_c: 72,
          power_w: 382.4,
          power_limit_w: 450,
        },
        {
          index: 1,
          name: "NVIDIA GeForce RTX 4090",
          vendor: "NVIDIA",
          util_percent: 84.0,
          mem_used_mb: 18940,
          mem_total_mb: 24564,
          mem_percent: 77.1,
          temp_c: 69,
          power_w: 365.1,
          power_limit_w: 450,
        },
      ],
      disks: [
        {
          mount: "/",
          device: "/dev/nvme0n1p2",
          fs_type: "ext4",
          total_bytes: 1000 * 1024 ** 3,
          used_bytes: 412 * 1024 ** 3,
          avail_bytes: 588 * 1024 ** 3,
          usage_percent: 41.2,
        },
        {
          mount: "/data/datasets",
          device: "/dev/nvme1n1p1",
          fs_type: "xfs",
          total_bytes: 4000 * 1024 ** 3,
          used_bytes: 3120 * 1024 ** 3,
          avail_bytes: 880 * 1024 ** 3,
          usage_percent: 78.0,
        },
      ],
      disk_io: {
        read_bytes_per_sec: 142 * 1024 * 1024,
        write_bytes_per_sec: 38 * 1024 * 1024,
      },
      network: {
        total_rx_bytes_per_sec: 48.5 * 1024 * 1024,
        total_tx_bytes_per_sec: 19.2 * 1024 * 1024,
        interfaces: [
          {
            name: "eno1",
            rx_bytes_per_sec: 48.5 * 1024 * 1024,
            tx_bytes_per_sec: 19.2 * 1024 * 1024,
            rx_total_bytes: 14.2 * 1024 ** 4,
            tx_total_bytes: 6.8 * 1024 ** 4,
          },
        ],
      },
      history: makeHistory(42, 65, 86, 48e6, 19e6, 140e6, 38e6),
    },
    "demo-web-02": {
      server_id: "demo-web-02",
      status: "online",
      status_message: null,
      detected_os: "linux",
      collected_at_ms: now,
      latency_ms: 28,
      system: {
        hostname: "prod-api-gw-02",
        os_name: "Debian GNU/Linux 12 (bookworm)",
        kernel: "6.1.0-28-amd64",
        arch: "x86_64",
        cpu_model: "Intel(R) Xeon(R) Platinum 8369B CPU @ 2.70GHz",
        cpu_cores: 8,
        uptime_secs: 64 * 86400 + 11 * 3600,
      },
      cpu: {
        usage_percent: 23.4,
        user_percent: 18.2,
        system_percent: 4.9,
        iowait_percent: 0.3,
        load_1: 1.45,
        load_5: 1.32,
        load_15: 1.18,
      },
      memory: {
        total_bytes: 16 * 1024 ** 3,
        used_bytes: 7.4 * 1024 ** 3,
        available_bytes: 8.6 * 1024 ** 3,
        usage_percent: 46.3,
        swap_total_bytes: 4 * 1024 ** 3,
        swap_used_bytes: 0.2 * 1024 ** 3,
        swap_percent: 5.0,
      },
      gpus: [],
      disks: [
        {
          mount: "/",
          device: "/dev/vda1",
          fs_type: "ext4",
          total_bytes: 120 * 1024 ** 3,
          used_bytes: 58 * 1024 ** 3,
          avail_bytes: 62 * 1024 ** 3,
          usage_percent: 48.3,
        },
      ],
      disk_io: {
        read_bytes_per_sec: 1.8 * 1024 * 1024,
        write_bytes_per_sec: 4.2 * 1024 * 1024,
      },
      network: {
        total_rx_bytes_per_sec: 12.4 * 1024 * 1024,
        total_tx_bytes_per_sec: 26.8 * 1024 * 1024,
        interfaces: [
          {
            name: "eth0",
            rx_bytes_per_sec: 12.4 * 1024 * 1024,
            tx_bytes_per_sec: 26.8 * 1024 * 1024,
            rx_total_bytes: 820 * 1024 ** 3,
            tx_total_bytes: 1.9 * 1024 ** 4,
          },
        ],
      },
      history: makeHistory(23, 46, null, 12e6, 27e6, 2e6, 4e6),
    },
    "demo-win-03": {
      server_id: "demo-win-03",
      status: "online",
      status_message: null,
      detected_os: "windows",
      collected_at_ms: now,
      latency_ms: 19,
      system: {
        hostname: "WIN11-LITE-VM",
        os_name: "Windows 11 Pro 24H2",
        kernel: "10.0.26100.0",
        arch: "AMD64",
        cpu_model: "Intel(R) Xeon(R) Gold 6248R CPU @ 3.00GHz",
        cpu_cores: 2,
        uptime_secs: 5 * 86400 + 3 * 3600,
      },
      cpu: {
        usage_percent: 14.8,
        user_percent: 9.4,
        system_percent: 5.4,
        iowait_percent: 0,
        load_1: null,
        load_5: null,
        load_15: null,
      },
      memory: {
        total_bytes: 1024 * 1024 ** 2,
        used_bytes: 742 * 1024 ** 2,
        available_bytes: 282 * 1024 ** 2,
        usage_percent: 72.5,
        swap_total_bytes: 2048 * 1024 ** 2,
        swap_used_bytes: 512 * 1024 ** 2,
        swap_percent: 25.0,
      },
      gpus: [],
      disks: [
        {
          mount: "C:\\",
          device: "C:\\",
          fs_type: "NTFS",
          total_bytes: 60 * 1024 ** 3,
          used_bytes: 34.5 * 1024 ** 3,
          avail_bytes: 25.5 * 1024 ** 3,
          usage_percent: 57.5,
        },
      ],
      disk_io: {
        read_bytes_per_sec: 420 * 1024,
        write_bytes_per_sec: 280 * 1024,
      },
      network: {
        total_rx_bytes_per_sec: 310 * 1024,
        total_tx_bytes_per_sec: 145 * 1024,
        interfaces: [
          {
            name: "Ethernet0",
            rx_bytes_per_sec: 310 * 1024,
            tx_bytes_per_sec: 145 * 1024,
            rx_total_bytes: 12.4 * 1024 ** 3,
            tx_total_bytes: 4.9 * 1024 ** 3,
          },
        ],
      },
      history: makeHistory(15, 72, null, 310e3, 145e3, 420e3, 280e3),
    },
    "demo-nas-04": {
      server_id: "demo-nas-04",
      status: "online",
      status_message: null,
      detected_os: "linux",
      collected_at_ms: now,
      latency_ms: 9,
      system: {
        hostname: "storage-nas-04",
        os_name: "Rocky Linux 9.4",
        kernel: "5.14.0-427.el9.x86_64",
        arch: "x86_64",
        cpu_model: "Intel(R) Xeon(R) Silver 4314 CPU @ 2.40GHz",
        cpu_cores: 16,
        uptime_secs: 112 * 86400 + 2 * 3600,
      },
      cpu: {
        usage_percent: 8.5,
        user_percent: 4.1,
        system_percent: 3.1,
        iowait_percent: 1.3,
        load_1: 0.72,
        load_5: 0.65,
        load_15: 0.59,
      },
      memory: {
        total_bytes: 64 * 1024 ** 3,
        used_bytes: 21.4 * 1024 ** 3,
        available_bytes: 42.6 * 1024 ** 3,
        usage_percent: 33.4,
        swap_total_bytes: 8 * 1024 ** 3,
        swap_used_bytes: 0,
        swap_percent: 0,
      },
      gpus: [],
      disks: [
        {
          mount: "/",
          device: "/dev/sda2",
          fs_type: "xfs",
          total_bytes: 256 * 1024 ** 3,
          used_bytes: 64 * 1024 ** 3,
          avail_bytes: 192 * 1024 ** 3,
          usage_percent: 25.0,
        },
        {
          mount: "/mnt/pool0",
          device: "/dev/md0",
          fs_type: "xfs",
          total_bytes: 32 * 1024 ** 4,
          used_bytes: 28.4 * 1024 ** 4,
          avail_bytes: 3.6 * 1024 ** 4,
          usage_percent: 88.8,
        },
      ],
      disk_io: {
        read_bytes_per_sec: 285 * 1024 * 1024,
        write_bytes_per_sec: 118 * 1024 * 1024,
      },
      network: {
        total_rx_bytes_per_sec: 115 * 1024 * 1024,
        total_tx_bytes_per_sec: 245 * 1024 * 1024,
        interfaces: [
          {
            name: "bond0",
            rx_bytes_per_sec: 115 * 1024 * 1024,
            tx_bytes_per_sec: 245 * 1024 * 1024,
            rx_total_bytes: 95 * 1024 ** 4,
            tx_total_bytes: 184 * 1024 ** 4,
          },
        ],
      },
      history: makeHistory(8.5, 33.4, null, 115e6, 245e6, 285e6, 118e6),
    },
    "demo-win-gpu-05": {
      server_id: "demo-win-gpu-05",
      status: "online",
      status_message: null,
      detected_os: "windows",
      collected_at_ms: now,
      latency_ms: 21,
      system: {
        hostname: "RENDER-NODE-05",
        os_name: "Windows Server 2022 Datacenter",
        kernel: "10.0.20348.0",
        arch: "AMD64",
        cpu_model: "AMD Ryzen Threadripper PRO 5975WX 32-Cores",
        cpu_cores: 64,
        uptime_secs: 29 * 86400 + 9 * 3600,
      },
      cpu: {
        usage_percent: 68.4,
        user_percent: 61.0,
        system_percent: 7.4,
        iowait_percent: 0,
        load_1: null,
        load_5: null,
        load_15: null,
      },
      memory: {
        total_bytes: 128 * 1024 ** 3,
        used_bytes: 79.4 * 1024 ** 3,
        available_bytes: 48.6 * 1024 ** 3,
        usage_percent: 62.0,
        swap_total_bytes: 16 * 1024 ** 3,
        swap_used_bytes: 2.1 * 1024 ** 3,
        swap_percent: 13.1,
      },
      gpus: [
        {
          index: 0,
          name: "NVIDIA RTX A6000",
          vendor: "NVIDIA",
          util_percent: 61.0,
          mem_used_mb: 24576,
          mem_total_mb: 49140,
          mem_percent: 50.0,
          temp_c: 64,
          power_w: 224.0,
          power_limit_w: 300.0,
        },
      ],
      disks: [
        {
          mount: "C:\\",
          device: "C:\\",
          fs_type: "NTFS",
          total_bytes: 500 * 1024 ** 3,
          used_bytes: 215 * 1024 ** 3,
          avail_bytes: 285 * 1024 ** 3,
          usage_percent: 43.0,
        },
        {
          mount: "D:\\",
          device: "D:\\",
          fs_type: "NTFS",
          total_bytes: 2000 * 1024 ** 3,
          used_bytes: 1410 * 1024 ** 3,
          avail_bytes: 590 * 1024 ** 3,
          usage_percent: 70.5,
        },
      ],
      disk_io: {
        read_bytes_per_sec: 54 * 1024 * 1024,
        write_bytes_per_sec: 82 * 1024 * 1024,
      },
      network: {
        total_rx_bytes_per_sec: 22 * 1024 * 1024,
        total_tx_bytes_per_sec: 34 * 1024 * 1024,
        interfaces: [
          {
            name: "Ethernet 10GbE",
            rx_bytes_per_sec: 22 * 1024 * 1024,
            tx_bytes_per_sec: 34 * 1024 * 1024,
            rx_total_bytes: 3.1 * 1024 ** 4,
            tx_total_bytes: 4.5 * 1024 ** 4,
          },
        ],
      },
      history: makeHistory(68, 62, 61, 22e6, 34e6, 54e6, 82e6),
    },
  };
}

export function stepDemoSnapshots(
  prev: Record<string, ServerMetricsSnapshot>,
  intervalSecs: number
): Record<string, ServerMetricsSnapshot> {
  const now = Date.now();
  const next: Record<string, ServerMetricsSnapshot> = {};
  for (const [id, snap] of Object.entries(prev)) {
    const cpu = jitter(snap.cpu.usage_percent, 6, 1, 99);
    const mem = jitter(snap.memory.usage_percent, 1.4, 8, 97);
    const usedMem = Math.round((snap.memory.total_bytes * mem) / 100);
    const gpus = snap.gpus.map((g) => {
      const util = jitter(g.util_percent, 7, 0, 100);
      const memPct = jitter(g.mem_percent, 1.5, 5, 98);
      return {
        ...g,
        util_percent: util,
        mem_percent: memPct,
        mem_used_mb: Math.round((g.mem_total_mb * memPct) / 100),
        temp_c: g.temp_c !== null ? Math.round(jitter(g.temp_c, 2, 32, 89)) : null,
        power_w:
          g.power_w !== null && g.power_limit_w
            ? Math.round(jitter(g.power_w, 18, 25, g.power_limit_w) * 10) / 10
            : g.power_w,
      };
    });
    const rx = Math.max(2000, jitter(snap.network.total_rx_bytes_per_sec, snap.network.total_rx_bytes_per_sec * 0.35 + 50000, 1000, 1e10));
    const tx = Math.max(1000, jitter(snap.network.total_tx_bytes_per_sec, snap.network.total_tx_bytes_per_sec * 0.35 + 30000, 1000, 1e10));
    const dr = Math.max(0, jitter(snap.disk_io.read_bytes_per_sec, snap.disk_io.read_bytes_per_sec * 0.4 + 20000, 0, 1e10));
    const dw = Math.max(0, jitter(snap.disk_io.write_bytes_per_sec, snap.disk_io.write_bytes_per_sec * 0.4 + 20000, 0, 1e10));

    const maxGpu = gpus.length > 0 ? Math.max(...gpus.map((g) => g.util_percent)) : null;
    const history = [
      ...snap.history,
      {
        ts_ms: now,
        cpu_pct: cpu,
        mem_pct: mem,
        gpu_pct: maxGpu,
        net_rx_bps: rx,
        net_tx_bps: tx,
        disk_read_bps: dr,
        disk_write_bps: dw,
      },
    ].slice(-60);

    next[id] = {
      ...snap,
      collected_at_ms: now,
      latency_ms: Math.max(4, Math.round(jitter(snap.latency_ms ?? 18, 4, 4, 120))),
      system: { ...snap.system, uptime_secs: snap.system.uptime_secs + intervalSecs },
      cpu: { ...snap.cpu, usage_percent: cpu },
      memory: {
        ...snap.memory,
        usage_percent: mem,
        used_bytes: usedMem,
        available_bytes: snap.memory.total_bytes - usedMem,
      },
      gpus,
      disk_io: { read_bytes_per_sec: dr, write_bytes_per_sec: dw },
      network: {
        total_rx_bytes_per_sec: rx,
        total_tx_bytes_per_sec: tx,
        interfaces: snap.network.interfaces.map((iface) => ({
          ...iface,
          rx_bytes_per_sec: rx,
          tx_bytes_per_sec: tx,
          rx_total_bytes: iface.rx_total_bytes + Math.round(rx * intervalSecs),
          tx_total_bytes: iface.tx_total_bytes + Math.round(tx * intervalSecs),
        })),
      },
      history,
    };
  }
  return next;
}
