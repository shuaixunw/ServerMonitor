# ServerMonitor - 轻量级 SSH 远程服务器资源监控

[English](README.md)

一款基于 **Tauri v2 + Rust (`russh`) + React** 开发的 Windows 独立桌面软件，通过**单一持久 SSH 连接**实时监控多台远程 **Linux** 与 **Windows (OpenSSH)** 服务器的资源占用情况，**无需在远程服务器安装任何 Agent**，极大幅度降低远程 CPU 与内存开销。

![ServerMonitor 界面预览](docs/screenshot.png)

## 核心特点

- **极低远程服务器资源占用（零 Agent 部署）**
  - 每台服务器仅维持 **1 条持久 SSH 长连接 + 1 条常驻轻量采集通道**，避免每 5–10 秒重复 SSH 握手 / PAM 认证 / Shell 冷启动造成的 CPU 峰值；断线自动指数退避重连。
  - **Linux 节点**：常驻 `/bin/sh -s` 阻塞等待，静态硬件信息与 GPU 存在性仅在连接时探测一次；每轮仅通过 Shell 内建直接读取 `/proc/stat`、`/proc/meminfo`、`/proc/loadavg`、`/proc/uptime`、`/proc/net/dev`、`/proc/diskstats` 并执行一次 `df -kPl`；无 GPU 时零额外开销，有 NVIDIA GPU 时自动采集 `nvidia-smi`，有 AMD GPU 时零进程直接读取 `/sys/class/drm` sysfs。
  - **Windows (OpenSSH) 节点**：常驻单个无配置文件 `powershell.exe`，直接通过 Win32 API（`GetSystemTimes`、`GlobalMemoryStatusEx`）与 `.NET`（`Registry`、`DriveInfo`、`NetworkInterface`）采集，**不调用高开销 WMI (`Get-CimInstance`)**，对低配/1GB 内存 Windows 虚拟机也非常友好。
- **全面指标覆盖**
  - **CPU**：总占用、用户态 / 内核态 / I/O 等待占比、核心数、Load Average（1/5/15m）
  - **内存**：物理内存占用、可用容量、Swap / 页面文件占用
  - **GPU（自动检测）**：支持多卡 NVIDIA / AMD GPU，展示核心占用、显存占用、温度与功耗
  - **磁盘**：各物理分区/盘符容量占用 + 实时读写吞吐（MB/s）
  - **网络**：实时总下行/上行速率 + 分网卡流量与累计收发统计
  - **实时历史趋势图**：每台服务器内置最近 60 次采样的轻量 SVG 趋势曲线
- **多服务器管理与下拉展示**
  - 垂直滚动列表（下拉条）支持流畅浏览数十台服务器，并提供**标准 / 紧凑视图**切换
  - 点击任意服务器卡片即可**下拉展开详情面板**，查看完整系统信息、趋势曲线、多 GPU 卡片、全部分区与网卡明细
  - 支持 **5s / 7s / 10s** 快捷刷新间隔（支持 3–60 秒自定义）、立即刷新、单台暂停/恢复、分组筛选、搜索、排序、窗口置顶以及**最小化到系统托盘**（托盘悬停显示实时在线数与平均 CPU，右键可快速显示/刷新/开关托盘驻留/退出）
- **安全与便捷配置**
  - 支持 **SSH 私钥（含口令）**、**密码（含 keyboard-interactive 回退）** 与 **跳板机 (ProxyJump / Bastion)**
  - 支持保存前 **测试 SSH 连接** 与一键 **从本机 `~/.ssh/config` 批量导入**
  - 所有保存的密码与私钥口令均通过本机 **Windows DPAPI** 加密后存储于 `%APPDATA%\ServerMonitor\config.json`

## 下载使用

前往 [Releases](https://github.com/shuaixunw/ServerMonitor/releases) 下载独立单文件 `ServerMonitor-v1.1.0-win-x64.exe`，双击即可运行（需 Windows 10/11 系统自带的 WebView2 运行时）。

## 从源码编译

前置环境：[Node.js](https://nodejs.org/) (18+)、[Rust](https://rustup.rs/) 与 Windows MSVC 工具链。

```powershell
npm install
.\build.ps1
```

编译产物将输出到 `.\ServerMonitor.exe`。

## 开源协议

[MIT](LICENSE)
