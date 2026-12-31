# ServerMonitor

[中文文档](README_zh.md)

An ultra-lightweight Windows desktop application (built with **Tauri v2 + Rust `russh` + React**) for real-time resource monitoring of multiple remote **Linux** and **Windows (OpenSSH)** servers over SSH — with **zero remote agent installation** and minimal remote CPU/RAM overhead.

![ServerMonitor Dashboard](docs/screenshot.png)

## Key Features

- **Minimal Remote Server Overhead (Zero Agent Required)**
  - Maintains **one persistent SSH connection + one lightweight resident collector channel** per server, avoiding repeated SSH handshakes, PAM authentication, and shell cold-start CPU spikes on every 5–10s poll.
  - **Linux**: Keeps a single `/bin/sh -s` process blocked on `read`. Static hardware info and GPU availability are probed once on connect; each tick reads `/proc/stat`, `/proc/meminfo`, `/proc/loadavg`, `/proc/uptime`, `/proc/net/dev`, `/proc/diskstats` via shell builtins plus `df -kPl`. On servers without a GPU, zero GPU commands are run; NVIDIA GPUs use `nvidia-smi` and AMD GPUs are read directly from `/sys/class/drm` sysfs.
  - **Windows (OpenSSH)**: Keeps a single `-NoProfile` PowerShell process resident and queries Win32 APIs (`GetSystemTimes`, `GlobalMemoryStatusEx`) and `.NET` (`Registry`, `DriveInfo`, `NetworkInterface`) directly — **completely avoiding heavy WMI (`Get-CimInstance`) overhead**, keeping resource usage low even on 1 GB RAM Windows VMs.
- **Comprehensive Real-Time Telemetry**
  - **CPU**: Overall, user, system, I/O wait percentages, core count, and load averages (`1m / 5m / 15m`)
  - **Memory**: Physical RAM usage, available capacity, and Swap / PageFile usage
  - **GPU (Auto-Detected)**: Multi-GPU NVIDIA & AMD support with core utilization, VRAM usage, temperature, and power draw / limit
  - **Disk**: All physical mounts/drives capacity bars + live Read/Write throughput (MB/s)
  - **Network**: Live aggregate RX/TX speeds + per-interface throughput and cumulative transfer stats
  - **Inline History Sparklines**: Live 60-sample SVG trend charts per server
- **Scalable Multi-Server UI**
  - Smooth vertically scrollable server list with **Standard / Compact** density modes
  - Click any server card to **expand a detailed dropdown drawer** with system metadata, trend charts, per-GPU cards, disks, and NIC breakdown
  - Quick refresh interval selector (**5s / 7s / 10s** + custom 3–60s), instant refresh, pause/resume per host, group tags, search & status filter, custom ordering, always-on-top pin, and **minimize to system tray** (with live cluster status tooltip and tray context menu)
- **Convenient & Secure SSH Management**
  - Supports **SSH Private Keys** (with optional passphrase), **Password** (with `keyboard-interactive` fallback), and **ProxyJump / Bastion** hosts
  - Built-in **Test SSH Connection** diagnostics before saving
  - One-click batch import from local `~/.ssh/config`
  - Saved passwords and passphrases are encrypted locally using **Windows DPAPI** (`%APPDATA%\ServerMonitor\config.json`)

## Download & Run

Download the standalone `ServerMonitor-v1.1.0-win-x64.exe` from the [Releases](https://github.com/shuaixunw/ServerMonitor/releases) page and double-click to run (Windows 10/11 with WebView2 runtime).

## Build from Source

Prerequisites: [Node.js](https://nodejs.org/) (18+), [Rust](https://rustup.rs/), and Windows MSVC Build Tools (or LLVM + xwin toolchain).

```powershell
npm install
.\build.ps1
```

The standalone executable is written to `.\ServerMonitor.exe`.

## License

[MIT](LICENSE)
