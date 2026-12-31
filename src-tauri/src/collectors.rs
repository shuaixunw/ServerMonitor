use crate::models::{
    CpuMetrics, DetectedOs, DiskIoMetrics, DiskMetrics, GpuMetrics, MemoryMetrics,
    NetInterfaceMetrics, NetworkMetrics, SystemInfo,
};
use std::collections::{HashMap, HashSet};
use std::time::Instant;

pub const STATIC_BEGIN: &str = "===SM_STATIC_BEGIN===";
pub const STATIC_END: &str = "===SM_STATIC_END===";
pub const POLL_BEGIN: &str = "===SM_POLL_BEGIN===";
pub const POLL_END: &str = "===SM_POLL_END===";

pub fn linux_exec_cmd() -> String {
    let escaped = LINUX_COLLECTOR_SCRIPT.replace('\'', "'\"'\"'");
    format!("/bin/sh -c '{escaped}'")
}

/// Ultra-lightweight persistent POSIX shell collector for Linux.
/// Runs inside ONE persistent `/bin/sh -s` channel (zero SSH reconnects, zero agent install).
/// Only reads `/proc/*` via shell builtins + `df -kPl` (+ `nvidia-smi` ONLY if detected once at start).
pub const LINUX_COLLECTOR_SCRIPT: &str = r#"
export LC_ALL=C
NV_BIN=""
AMD_SYSFS=0
AMD_NAME=""

sm_static() {
  printf '===SM_STATIC_BEGIN===\n'
  HN=$(cat /proc/sys/kernel/hostname 2>/dev/null || hostname 2>/dev/null || echo unknown)
  printf 'HOST=%s\n' "$HN"
  OSN=""
  if [ -r /etc/os-release ]; then
    while IFS='=' read -r k v; do
      if [ "$k" = "PRETTY_NAME" ]; then
        OSN=$(printf '%s' "$v" | tr -d '"')
        break
      fi
    done < /etc/os-release
  fi
  [ -z "$OSN" ] && OSN=$(uname -s 2>/dev/null || echo Linux)
  printf 'OS=%s\n' "$OSN"
  printf 'KERNEL=%s\n' "$(uname -r 2>/dev/null)"
  printf 'ARCH=%s\n' "$(uname -m 2>/dev/null)"
  CORES=0
  MODEL=""
  if [ -r /proc/cpuinfo ]; then
    while IFS=':' read -r k v; do
      case "$k" in
        processor*) CORES=$((CORES + 1)) ;;
        "model name"*|"Model"*|"Hardware"*)
          if [ -z "$MODEL" ]; then MODEL="${v# }"; fi ;;
      esac
    done < /proc/cpuinfo
  fi
  [ "$CORES" -eq 0 ] && CORES=$(nproc 2>/dev/null || echo 1)
  printf 'CORES=%s\n' "$CORES"
  printf 'CPU_MODEL=%s\n' "$MODEL"
  if command -v nvidia-smi >/dev/null 2>&1; then
    NV_BIN=$(command -v nvidia-smi)
  elif [ -x /usr/bin/nvidia-smi ]; then
    NV_BIN=/usr/bin/nvidia-smi
  fi
  for d in /sys/class/drm/card[0-9]*/device/gpu_busy_percent; do
    if [ -r "$d" ]; then AMD_SYSFS=1; break; fi
  done
  if [ "$AMD_SYSFS" = "1" ]; then
    if command -v amd-smi >/dev/null 2>&1; then
      AMD_NAME=$(amd-smi static --asic 2>/dev/null | sed -n 's/.*MARKET_NAME:[[:space:]]*//p' | head -n 1)
    fi
    if [ -z "$AMD_NAME" ]; then
      for p in /sys/class/drm/card[0-9]*/device/product_name; do
        if [ -r "$p" ]; then
          read -r AMD_NAME < "$p" 2>/dev/null
          [ -n "$AMD_NAME" ] && break
        fi
      done
    fi
  fi
  if [ -n "$NV_BIN" ]; then
    printf 'HAS_NVIDIA=1\n'
  else
    printf 'HAS_NVIDIA=0\n'
  fi
  printf 'HAS_AMD=%s\n' "$AMD_SYSFS"
  printf '===SM_STATIC_END===\n'
}

sm_poll() {
  printf '===SM_POLL_BEGIN===\n'
  if [ -r /proc/uptime ]; then
    read -r UP _ < /proc/uptime
    printf 'UPTIME=%s\n' "$UP"
  fi
  if [ -r /proc/loadavg ]; then
    read -r L1 L5 L15 _ < /proc/loadavg
    printf 'LOAD=%s %s %s\n' "$L1" "$L5" "$L15"
  fi
  if [ -r /proc/stat ]; then
    read -r CPULINE < /proc/stat
    printf 'CPU=%s\n' "$CPULINE"
  fi
  printf -- '---MEM---\n'
  if [ -r /proc/meminfo ]; then
    while IFS=':' read -r k v; do
      case "$k" in
        MemTotal|MemFree|MemAvailable|Buffers|Cached|SReclaimable|SwapTotal|SwapFree)
          printf '%s=%s\n' "$k" "$v" ;;
      esac
    done < /proc/meminfo
  fi
  printf -- '---NET---\n'
  if [ -r /proc/net/dev ]; then
    while IFS= read -r line; do
      case "$line" in *:*) printf '%s\n' "$line" ;; esac
    done < /proc/net/dev
  fi
  printf -- '---DISKIO---\n'
  if [ -r /proc/diskstats ]; then
    while IFS= read -r line; do
      set -- $line
      case "$3" in
        sd[a-z]|sd[a-z][a-z]|vd[a-z]|xvd[a-z]|hd[a-z]|nvme[0-9]*n[0-9]*|mmcblk[0-9]*|md[0-9]*)
          case "$3" in *p[0-9]*) ;; *) printf '%s %s %s\n' "$3" "$6" "$10" ;; esac ;;
      esac
    done < /proc/diskstats
  fi
  printf -- '---DF---\n'
  df -kPl 2>/dev/null || df -kP 2>/dev/null
  printf -- '---GPU---\n'
  if [ -n "$NV_BIN" ]; then
    "$NV_BIN" --query-gpu=index,name,utilization.gpu,memory.used,memory.total,temperature.gpu,power.draw,power.limit --format=csv,noheader,nounits 2>/dev/null | while IFS= read -r g; do
      printf 'NV|%s\n' "$g"
    done
  fi
  if [ "$AMD_SYSFS" = "1" ]; then
    IDX=0
    for c in /sys/class/drm/card[0-9]*/device; do
      if [ -r "$c/gpu_busy_percent" ]; then
        BUSY=0; USED=0; TOT=0; TEMP=""; PWR=""; PCAP=""
        read -r BUSY < "$c/gpu_busy_percent" 2>/dev/null
        [ -r "$c/mem_info_vram_used" ] && read -r USED < "$c/mem_info_vram_used" 2>/dev/null
        [ -r "$c/mem_info_vram_total" ] && read -r TOT < "$c/mem_info_vram_total" 2>/dev/null
        for t in "$c"/hwmon/hwmon*/temp1_input "$c"/hwmon/hwmon*/temp2_input "$c"/hwmon/hwmon*/temp3_input; do
          if [ -r "$t" ]; then read -r TEMP < "$t" 2>/dev/null; [ -n "$TEMP" ] && break; fi
        done
        for pw in "$c"/hwmon/hwmon*/power1_average "$c"/hwmon/hwmon*/power1_input; do
          if [ -r "$pw" ]; then read -r PWR < "$pw" 2>/dev/null; [ -n "$PWR" ] && break; fi
        done
        for pc in "$c"/hwmon/hwmon*/power1_cap; do
          if [ -r "$pc" ]; then read -r PCAP < "$pc" 2>/dev/null; [ -n "$PCAP" ] && break; fi
        done
        GNAME="$AMD_NAME"
        [ -z "$GNAME" ] && GNAME="AMD GPU $IDX"
        printf 'AMD|%s|%s|%s|%s|%s|%s|%s|%s\n' "$IDX" "$GNAME" "$BUSY" "$USED" "$TOT" "$TEMP" "$PWR" "$PCAP"
        IDX=$((IDX + 1))
      fi
    done
  fi
  printf '===SM_POLL_END===\n'
}

sm_static
while IFS= read -r SM_CMD; do
  case "$SM_CMD" in
    POLL) sm_poll ;;
    QUIT) break ;;
  esac
done
"#;

/// Ultra-lightweight persistent PowerShell collector for Windows (OpenSSH).
/// Uses direct Win32 APIs (GetSystemTimes + GlobalMemoryStatusEx) & .NET Registry/IO/Network
/// without WMI (Get-CimInstance) and without triggering PowerShell module auto-loading,
/// keeping CPU near 0% and memory minimal even on 1GB Windows VMs.
pub const WINDOWS_SCRIPT_EOF: &str = "__SM_EOF__";

pub fn windows_encoded_loader_cmd() -> String {
    use base64::engine::general_purpose::STANDARD as B64;
    use base64::Engine;
    let loader = "$sb=[Text.StringBuilder]::new();while(($l=[Console]::In.ReadLine()) -ne '__SM_EOF__'){if($null -eq $l){exit};$null=$sb.AppendLine($l)};Invoke-Expression $sb.ToString()";
    let utf16le: Vec<u8> = loader
        .encode_utf16()
        .flat_map(|u| u.to_le_bytes())
        .collect();
    format!(
        "powershell.exe -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -EncodedCommand {}",
        B64.encode(utf16le)
    )
}

pub const WINDOWS_COLLECTOR_SCRIPT: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
$ProgressPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$OutputEncoding = [Console]::OutputEncoding

$script:UseNative = $false
try {
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class SmWin32 {
    [StructLayout(LayoutKind.Sequential)]
    public struct FILETIME { public uint dwLowDateTime; public uint dwHighDateTime; }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Auto)]
    public struct MEMORYSTATUSEX {
        public uint dwLength;
        public uint dwMemoryLoad;
        public ulong ullTotalPhys;
        public ulong ullAvailPhys;
        public ulong ullTotalPageFile;
        public ulong ullAvailPageFile;
        public ulong ullTotalVirtual;
        public ulong ullAvailVirtual;
        public ulong ullAvailExtendedVirtual;
    }
    [DllImport("kernel32.dll", SetLastError = true)]
    public static extern bool GetSystemTimes(out FILETIME idle, out FILETIME kernel, out FILETIME user);
    [DllImport("kernel32.dll", CharSet = CharSet.Auto, SetLastError = true)]
    public static extern bool GlobalMemoryStatusEx(ref MEMORYSTATUSEX lpBuffer);
    [DllImport("kernel32.dll")]
    public static extern ulong GetTickCount64();

    public static ulong FtToU64(FILETIME ft) {
        return (((ulong)ft.dwHighDateTime) << 32) | ft.dwLowDateTime;
    }
    public static string CpuTicks() {
        FILETIME i, k, u;
        if (GetSystemTimes(out i, out k, out u)) {
            return FtToU64(i) + " " + FtToU64(k) + " " + FtToU64(u);
        }
        return "";
    }
    public static string MemStats() {
        MEMORYSTATUSEX m = new MEMORYSTATUSEX();
        m.dwLength = (uint)Marshal.SizeOf(typeof(MEMORYSTATUSEX));
        if (GlobalMemoryStatusEx(ref m)) {
            return m.ullTotalPhys + " " + m.ullAvailPhys + " " + m.ullTotalPageFile + " " + m.ullAvailPageFile;
        }
        return "";
    }
}
"@ -Language CSharp
$script:UseNative = $true
} catch {
  $script:UseNative = $false
}

$script:NvBin = $null
$nvCands = @(
  "$env:SystemRoot\System32\nvidia-smi.exe",
  "$env:ProgramFiles\NVIDIA Corporation\NVSMI\nvidia-smi.exe"
)
if ($env:PATH) {
  foreach ($dir in $env:PATH.Split(';')) {
    if ($dir) { $nvCands += [System.IO.Path]::Combine($dir.Trim(), 'nvidia-smi.exe') }
  }
}
foreach ($cand in $nvCands) {
  if ($cand -and [System.IO.File]::Exists($cand)) { $script:NvBin = $cand; break }
}

$script:DiskReadPc = $null
$script:DiskWritePc = $null
try {
  $script:DiskReadPc = [System.Diagnostics.PerformanceCounter]::new('PhysicalDisk', 'Disk Read Bytes/sec', '_Total')
  $script:DiskWritePc = [System.Diagnostics.PerformanceCounter]::new('PhysicalDisk', 'Disk Write Bytes/sec', '_Total')
  $null = $script:DiskReadPc.NextValue()
  $null = $script:DiskWritePc.NextValue()
} catch {
  $script:DiskReadPc = $null
  $script:DiskWritePc = $null
}

function Invoke-SmStatic {
  [Console]::Out.WriteLine('===SM_STATIC_BEGIN===')
  [Console]::Out.WriteLine("HOST=$env:COMPUTERNAME")
  $regKey = 'HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
  $prod = [string][Microsoft.Win32.Registry]::GetValue($regKey, 'ProductName', 'Windows')
  if (-not $prod) { $prod = 'Windows' }
  $buildStr = [string][Microsoft.Win32.Registry]::GetValue($regKey, 'CurrentBuildNumber', '0')
  $build = 0; [void][int]::TryParse($buildStr, [ref]$build)
  if ($build -ge 22000 -and $prod -like '*Windows 10*') { $prod = $prod -replace 'Windows 10', 'Windows 11' }
  $disp = [string][Microsoft.Win32.Registry]::GetValue($regKey, 'DisplayVersion', '')
  if ($disp) { $disp = " $disp" }
  [Console]::Out.WriteLine("OS=$prod$disp")
  [Console]::Out.WriteLine("KERNEL=$([System.Environment]::OSVersion.Version.ToString())")
  [Console]::Out.WriteLine("ARCH=$env:PROCESSOR_ARCHITECTURE")
  [Console]::Out.WriteLine("CORES=$([System.Environment]::ProcessorCount)")
  $cpuName = [string][Microsoft.Win32.Registry]::GetValue('HKEY_LOCAL_MACHINE\HARDWARE\DESCRIPTION\System\CentralProcessor\0', 'ProcessorNameString', '')
  if (-not $cpuName) { $cpuName = $env:PROCESSOR_IDENTIFIER }
  [Console]::Out.WriteLine("CPU_MODEL=$($cpuName.Trim())")
  [Console]::Out.WriteLine("HAS_NVIDIA=$(if ($script:NvBin) { '1' } else { '0' })")
  [Console]::Out.WriteLine('HAS_AMD=0')
  [Console]::Out.WriteLine('===SM_STATIC_END===')
  [Console]::Out.Flush()
}

function Invoke-SmPoll {
  $sb = [System.Text.StringBuilder]::new(2048)
  $null = $sb.AppendLine('===SM_POLL_BEGIN===')
  if ($script:UseNative) {
    $up = [math]::Floor([SmWin32]::GetTickCount64() / 1000)
    $null = $sb.AppendLine("UPTIME=$up")
    $null = $sb.AppendLine("WINCPU=$([SmWin32]::CpuTicks())")
    $null = $sb.AppendLine("WINMEM=$([SmWin32]::MemStats())")
  } else {
    $os = Get-CimInstance Win32_OperatingSystem
    $up = [math]::Floor(((Get-Date) - $os.LastBootUpTime).TotalSeconds)
    $null = $sb.AppendLine("UPTIME=$up")
    $cpuLoad = (Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average
    $null = $sb.AppendLine("WINCPU_PCT=$cpuLoad")
    $tot = [uint64]$os.TotalVisibleMemorySize * 1024
    $avail = [uint64]$os.FreePhysicalMemory * 1024
    $null = $sb.AppendLine("WINMEM=$tot $avail 0 0")
  }
  $null = $sb.AppendLine('---DISKIO---')
  if ($script:DiskReadPc -and $script:DiskWritePc) {
    try {
      $r = [math]::Round($script:DiskReadPc.NextValue(), 1)
      $w = [math]::Round($script:DiskWritePc.NextValue(), 1)
      $null = $sb.AppendLine("WINIO=$r $w")
    } catch {}
  }
  $null = $sb.AppendLine('---DF---')
  foreach ($d in [System.IO.DriveInfo]::GetDrives()) {
    try {
      if ($d.DriveType -eq [System.IO.DriveType]::Fixed -and $d.IsReady -and $d.TotalSize -gt 0) {
        $used = $d.TotalSize - $d.AvailableFreeSpace
        $null = $sb.AppendLine("WINDRV|$($d.Name)|$($d.DriveFormat)|$($d.TotalSize)|$used|$($d.AvailableFreeSpace)")
      }
    } catch {}
  }
  $null = $sb.AppendLine('---NET---')
  foreach ($ni in [System.Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces()) {
    try {
      if ($ni.OperationalStatus -eq 'Up' -and $ni.NetworkInterfaceType -ne 'Loopback') {
        $st = $ni.GetIPStatistics()
        $null = $sb.AppendLine("WINNET|$($ni.Name)|$($st.BytesReceived)|$($st.BytesSent)")
      }
    } catch {}
  }
  $null = $sb.AppendLine('---GPU---')
  if ($script:NvBin) {
    try {
      $gpuOut = & $script:NvBin --query-gpu=index,name,utilization.gpu,memory.used,memory.total,temperature.gpu,power.draw,power.limit --format=csv,noheader,nounits 2>$null
      foreach ($g in $gpuOut) {
        if ($g) { $null = $sb.AppendLine("NV|$g") }
      }
    } catch {}
  }
  $null = $sb.AppendLine('===SM_POLL_END===')
  [Console]::Out.Write($sb.ToString())
  [Console]::Out.Flush()
}

Invoke-SmStatic
while ($null -ne ($line = [Console]::In.ReadLine())) {
  $cmd = $line.Trim()
  if ($cmd -eq 'POLL') { Invoke-SmPoll }
  elseif ($cmd -eq 'QUIT') { break }
}
"#;

#[derive(Debug, Default, Clone)]
pub struct StaticProbeInfo {
    pub system: SystemInfo,
    pub has_nvidia: bool,
    pub has_amd: bool,
}

#[derive(Debug, Default, Clone)]
pub struct PrevLinuxCpu {
    pub user: u64,
    pub nice: u64,
    pub system: u64,
    pub idle: u64,
    pub iowait: u64,
    pub irq: u64,
    pub softirq: u64,
    pub steal: u64,
}

#[derive(Debug, Default, Clone)]
pub struct PrevWinCpu {
    pub idle: u64,
    pub kernel: u64,
    pub user: u64,
}

#[derive(Debug, Default, Clone)]
pub struct PrevCounters {
    pub last_ts: Option<Instant>,
    pub linux_cpu: Option<PrevLinuxCpu>,
    pub win_cpu: Option<PrevWinCpu>,
    pub net_bytes: HashMap<String, (u64, u64)>,
    pub disk_sectors: Option<(u64, u64)>,
}

#[derive(Debug, Default, Clone)]
pub struct ParsedPoll {
    pub uptime_secs: u64,
    pub cpu: CpuMetrics,
    pub memory: MemoryMetrics,
    pub gpus: Vec<GpuMetrics>,
    pub disks: Vec<DiskMetrics>,
    pub disk_io: DiskIoMetrics,
    pub network: NetworkMetrics,
}

pub fn parse_static_block(block: &str) -> StaticProbeInfo {
    let mut info = StaticProbeInfo::default();
    for line in block.lines() {
        let line = line.trim();
        if let Some((k, v)) = line.split_once('=') {
            let v = v.trim();
            match k {
                "HOST" => info.system.hostname = v.to_string(),
                "OS" => info.system.os_name = v.to_string(),
                "KERNEL" => info.system.kernel = v.to_string(),
                "ARCH" => info.system.arch = v.to_string(),
                "CORES" => info.system.cpu_cores = v.parse::<u32>().unwrap_or(1),
                "CPU_MODEL" => info.system.cpu_model = v.to_string(),
                "HAS_NVIDIA" => info.has_nvidia = v == "1",
                "HAS_AMD" => info.has_amd = v == "1",
                _ => {}
            }
        }
    }
    info
}

pub fn parse_poll_block(
    os: &DetectedOs,
    block: &str,
    prev: &mut PrevCounters,
    now: Instant,
) -> ParsedPoll {
    let dt_secs = prev
        .last_ts
        .map(|t| now.duration_since(t).as_secs_f64())
        .filter(|&d| d > 0.05)
        .unwrap_or(0.0);
    prev.last_ts = Some(now);

    let mut result = ParsedPoll::default();
    let mut section = "HEAD";

    let mut mem_kv: HashMap<String, u64> = HashMap::new();
    let mut cur_net: Vec<(String, u64, u64)> = Vec::new();
    let mut total_read_sectors: u64 = 0;
    let mut total_write_sectors: u64 = 0;
    let mut has_diskstats = false;
    let mut seen_disk_devs: HashSet<String> = HashSet::new();

    for raw_line in block.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line == POLL_BEGIN || line == POLL_END {
            continue;
        }
        match line {
            "---MEM---" => {
                section = "MEM";
                continue;
            }
            "---NET---" => {
                section = "NET";
                continue;
            }
            "---DISKIO---" => {
                section = "DISKIO";
                continue;
            }
            "---DF---" => {
                section = "DF";
                continue;
            }
            "---GPU---" => {
                section = "GPU";
                continue;
            }
            _ => {}
        }

        match section {
            "HEAD" => {
                if let Some(v) = line.strip_prefix("UPTIME=") {
                    result.uptime_secs = v.trim().parse::<f64>().unwrap_or(0.0) as u64;
                } else if let Some(v) = line.strip_prefix("LOAD=") {
                    let parts: Vec<f64> = v
                        .split_whitespace()
                        .filter_map(|s| s.parse::<f64>().ok())
                        .collect();
                    if parts.len() >= 3 {
                        result.cpu.load_1 = Some(parts[0]);
                        result.cpu.load_5 = Some(parts[1]);
                        result.cpu.load_15 = Some(parts[2]);
                    }
                } else if let Some(v) = line.strip_prefix("CPU=") {
                    parse_linux_cpu(v, prev, &mut result.cpu);
                } else if let Some(v) = line.strip_prefix("WINCPU=") {
                    parse_win_cpu(v, prev, &mut result.cpu);
                } else if let Some(v) = line.strip_prefix("WINCPU_PCT=") {
                    if let Ok(pct) = v.trim().parse::<f64>() {
                        result.cpu.usage_percent = pct.clamp(0.0, 100.0);
                    }
                } else if let Some(v) = line.strip_prefix("WINMEM=") {
                    parse_win_mem(v, &mut result.memory);
                }
            }
            "MEM" => {
                if let Some((k, v)) = line.split_once('=') {
                    let kb = v
                        .split_whitespace()
                        .next()
                        .and_then(|n| n.parse::<u64>().ok())
                        .unwrap_or(0);
                    mem_kv.insert(k.trim().to_string(), kb * 1024);
                }
            }
            "NET" => {
                if let Some(rest) = line.strip_prefix("WINNET|") {
                    let parts: Vec<&str> = rest.split('|').collect();
                    if parts.len() >= 3 {
                        let name = parts[0].trim().to_string();
                        let rx = parts[1].trim().parse::<u64>().unwrap_or(0);
                        let tx = parts[2].trim().parse::<u64>().unwrap_or(0);
                        cur_net.push((name, rx, tx));
                    }
                } else if let Some((iface, rest)) = line.split_once(':') {
                    let name = iface.trim().to_string();
                    let nums: Vec<u64> = rest
                        .split_whitespace()
                        .filter_map(|s| s.parse::<u64>().ok())
                        .collect();
                    if nums.len() >= 9 {
                        cur_net.push((name, nums[0], nums[8]));
                    }
                }
            }
            "DISKIO" => {
                if let Some(rest) = line.strip_prefix("WINIO=") {
                    let nums: Vec<f64> = rest
                        .split_whitespace()
                        .filter_map(|s| s.parse::<f64>().ok())
                        .collect();
                    if nums.len() >= 2 {
                        result.disk_io.read_bytes_per_sec = nums[0].max(0.0);
                        result.disk_io.write_bytes_per_sec = nums[1].max(0.0);
                    }
                } else {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() >= 3 {
                        let r = parts[1].parse::<u64>().unwrap_or(0);
                        let w = parts[2].parse::<u64>().unwrap_or(0);
                        total_read_sectors = total_read_sectors.saturating_add(r);
                        total_write_sectors = total_write_sectors.saturating_add(w);
                        has_diskstats = true;
                    }
                }
            }
            "DF" => {
                if let Some(rest) = line.strip_prefix("WINDRV|") {
                    let parts: Vec<&str> = rest.split('|').collect();
                    if parts.len() >= 5 {
                        let mount = parts[0].trim().to_string();
                        let fs_type = parts[1].trim().to_string();
                        let total = parts[2].trim().parse::<u64>().unwrap_or(0);
                        let used = parts[3].trim().parse::<u64>().unwrap_or(0);
                        let avail = parts[4].trim().parse::<u64>().unwrap_or(0);
                        if total > 0 {
                            let pct = (used as f64 / total as f64) * 100.0;
                            result.disks.push(DiskMetrics {
                                mount: mount.clone(),
                                device: mount,
                                fs_type,
                                total_bytes: total,
                                used_bytes: used,
                                avail_bytes: avail,
                                usage_percent: round1(pct.clamp(0.0, 100.0)),
                            });
                        }
                    }
                } else {
                    parse_linux_df_line(line, &mut seen_disk_devs, &mut result.disks);
                }
            }
            "GPU" => {
                if let Some(rest) = line.strip_prefix("NV|") {
                    if let Some(g) = parse_nvidia_csv(rest) {
                        result.gpus.push(g);
                    }
                } else if let Some(rest) = line.strip_prefix("AMD|") {
                    if let Some(g) = parse_amd_line(rest) {
                        result.gpus.push(g);
                    }
                }
            }
            _ => {}
        }
    }

    // Finalize Linux memory if collected
    if !mem_kv.is_empty() {
        let total = *mem_kv.get("MemTotal").unwrap_or(&0);
        let avail = if let Some(&a) = mem_kv.get("MemAvailable") {
            a
        } else {
            let free = *mem_kv.get("MemFree").unwrap_or(&0);
            let buffers = *mem_kv.get("Buffers").unwrap_or(&0);
            let cached = *mem_kv.get("Cached").unwrap_or(&0);
            let srecl = *mem_kv.get("SReclaimable").unwrap_or(&0);
            free.saturating_add(buffers)
                .saturating_add(cached)
                .saturating_add(srecl)
        };
        let used = total.saturating_sub(avail);
        let pct = if total > 0 {
            (used as f64 / total as f64) * 100.0
        } else {
            0.0
        };
        let swap_total = *mem_kv.get("SwapTotal").unwrap_or(&0);
        let swap_free = *mem_kv.get("SwapFree").unwrap_or(&0);
        let swap_used = swap_total.saturating_sub(swap_free);
        let swap_pct = if swap_total > 0 {
            (swap_used as f64 / swap_total as f64) * 100.0
        } else {
            0.0
        };
        result.memory = MemoryMetrics {
            total_bytes: total,
            used_bytes: used,
            available_bytes: avail,
            usage_percent: round1(pct.clamp(0.0, 100.0)),
            swap_total_bytes: swap_total,
            swap_used_bytes: swap_used,
            swap_percent: round1(swap_pct.clamp(0.0, 100.0)),
        };
    }

    // Finalize Linux Disk I/O deltas
    if has_diskstats {
        if let Some((prev_r, prev_w)) = prev.disk_sectors {
            if dt_secs > 0.0 {
                let dr = total_read_sectors.saturating_sub(prev_r) as f64 * 512.0 / dt_secs;
                let dw = total_write_sectors.saturating_sub(prev_w) as f64 * 512.0 / dt_secs;
                result.disk_io.read_bytes_per_sec = dr.max(0.0);
                result.disk_io.write_bytes_per_sec = dw.max(0.0);
            }
        }
        prev.disk_sectors = Some((total_read_sectors, total_write_sectors));
    }

    // Finalize Network RX/TX deltas
    let mut total_rx_bps = 0.0;
    let mut total_tx_bps = 0.0;
    let mut interfaces = Vec::new();
    for (name, rx, tx) in cur_net {
        let is_lo = name == "lo" || name.eq_ignore_ascii_case("loopback");
        let (rx_bps, tx_bps) = if let Some(&(prx, ptx)) = prev.net_bytes.get(&name) {
            if dt_secs > 0.0 {
                (
                    rx.saturating_sub(prx) as f64 / dt_secs,
                    tx.saturating_sub(ptx) as f64 / dt_secs,
                )
            } else {
                (0.0, 0.0)
            }
        } else {
            (0.0, 0.0)
        };
        prev.net_bytes.insert(name.clone(), (rx, tx));

        if is_lo {
            continue;
        }
        let is_virtual_linux = matches!(os, DetectedOs::Linux) && is_virtual_net_iface(&name);
        if !is_virtual_linux {
            total_rx_bps += rx_bps;
            total_tx_bps += tx_bps;
        }
        // Include physical interfaces and any virtual interface with traffic
        if !is_virtual_linux || rx_bps > 10.0 || tx_bps > 10.0 {
            interfaces.push(NetInterfaceMetrics {
                name,
                rx_bytes_per_sec: rx_bps,
                tx_bytes_per_sec: tx_bps,
                rx_total_bytes: rx,
                tx_total_bytes: tx,
            });
        }
    }
    // Sort interfaces: highest live throughput first, then total bytes
    interfaces.sort_by(|a, b| {
        let ta = a.rx_bytes_per_sec + a.tx_bytes_per_sec;
        let tb = b.rx_bytes_per_sec + b.tx_bytes_per_sec;
        tb.partial_cmp(&ta)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| (b.rx_total_bytes + b.tx_total_bytes).cmp(&(a.rx_total_bytes + a.tx_total_bytes)))
    });
    result.network = NetworkMetrics {
        total_rx_bytes_per_sec: total_rx_bps,
        total_tx_bytes_per_sec: total_tx_bps,
        interfaces,
    };

    // Sort disks: root / C:\ first, then by total size descending
    result.disks.sort_by(|a, b| {
        let a_root = a.mount == "/" || a.mount.eq_ignore_ascii_case("C:\\");
        let b_root = b.mount == "/" || b.mount.eq_ignore_ascii_case("C:\\");
        b_root
            .cmp(&a_root)
            .then_with(|| b.total_bytes.cmp(&a.total_bytes))
    });

    result
}

fn parse_linux_cpu(line: &str, prev: &mut PrevCounters, out: &mut CpuMetrics) {
    let nums: Vec<u64> = line
        .split_whitespace()
        .skip(1) // skip "cpu"
        .filter_map(|s| s.parse::<u64>().ok())
        .collect();
    if nums.len() < 4 {
        return;
    }
    let cur = PrevLinuxCpu {
        user: nums[0],
        nice: nums[1],
        system: nums[2],
        idle: nums[3],
        iowait: *nums.get(4).unwrap_or(&0),
        irq: *nums.get(5).unwrap_or(&0),
        softirq: *nums.get(6).unwrap_or(&0),
        steal: *nums.get(7).unwrap_or(&0),
    };
    if let Some(p) = &prev.linux_cpu {
        let du = cur.user.saturating_sub(p.user);
        let dn = cur.nice.saturating_sub(p.nice);
        let ds = cur.system.saturating_sub(p.system);
        let di = cur.idle.saturating_sub(p.idle);
        let dio = cur.iowait.saturating_sub(p.iowait);
        let dirq = cur.irq.saturating_sub(p.irq);
        let dsoft = cur.softirq.saturating_sub(p.softirq);
        let dsteal = cur.steal.saturating_sub(p.steal);

        let total = du + dn + ds + di + dio + dirq + dsoft + dsteal;
        if total > 0 {
            let tf = total as f64;
            let busy = total.saturating_sub(di + dio) as f64;
            out.usage_percent = round1((busy / tf * 100.0).clamp(0.0, 100.0));
            out.user_percent = round1(((du + dn) as f64 / tf * 100.0).clamp(0.0, 100.0));
            out.system_percent =
                round1(((ds + dirq + dsoft + dsteal) as f64 / tf * 100.0).clamp(0.0, 100.0));
            out.iowait_percent = round1((dio as f64 / tf * 100.0).clamp(0.0, 100.0));
        }
    }
    prev.linux_cpu = Some(cur);
}

fn parse_win_cpu(line: &str, prev: &mut PrevCounters, out: &mut CpuMetrics) {
    let nums: Vec<u64> = line
        .split_whitespace()
        .filter_map(|s| s.parse::<u64>().ok())
        .collect();
    if nums.len() < 3 {
        return;
    }
    let cur = PrevWinCpu {
        idle: nums[0],
        kernel: nums[1],
        user: nums[2],
    };
    if let Some(p) = &prev.win_cpu {
        let di = cur.idle.saturating_sub(p.idle);
        let dk = cur.kernel.saturating_sub(p.kernel);
        let du = cur.user.saturating_sub(p.user);
        let total = dk.saturating_add(du);
        if total > 0 {
            // In Win32 GetSystemTimes, kernel time INCLUDES idle time.
            let sys = dk.saturating_sub(di);
            let busy = sys.saturating_add(du);
            let tf = total as f64;
            out.usage_percent = round1((busy as f64 / tf * 100.0).clamp(0.0, 100.0));
            out.user_percent = round1((du as f64 / tf * 100.0).clamp(0.0, 100.0));
            out.system_percent = round1((sys as f64 / tf * 100.0).clamp(0.0, 100.0));
        }
    }
    prev.win_cpu = Some(cur);
}

fn parse_win_mem(line: &str, out: &mut MemoryMetrics) {
    let nums: Vec<u64> = line
        .split_whitespace()
        .filter_map(|s| s.parse::<u64>().ok())
        .collect();
    if nums.len() < 2 {
        return;
    }
    let total = nums[0];
    let avail = nums[1];
    let used = total.saturating_sub(avail);
    let pct = if total > 0 {
        (used as f64 / total as f64) * 100.0
    } else {
        0.0
    };
    // PageFile in GlobalMemoryStatusEx is Commit Limit (RAM + PageFile).
    let (swap_total, swap_used, swap_pct) = if nums.len() >= 4 && nums[2] > total {
        let pf_total = nums[2].saturating_sub(total);
        let commit_used = nums[2].saturating_sub(nums[3]);
        let pf_used = commit_used.saturating_sub(used).min(pf_total);
        let pct = if pf_total > 0 {
            (pf_used as f64 / pf_total as f64) * 100.0
        } else {
            0.0
        };
        (pf_total, pf_used, round1(pct.clamp(0.0, 100.0)))
    } else {
        (0, 0, 0.0)
    };
    *out = MemoryMetrics {
        total_bytes: total,
        used_bytes: used,
        available_bytes: avail,
        usage_percent: round1(pct.clamp(0.0, 100.0)),
        swap_total_bytes: swap_total,
        swap_used_bytes: swap_used,
        swap_percent: swap_pct,
    };
}

fn parse_linux_df_line(line: &str, seen_devs: &mut HashSet<String>, out: &mut Vec<DiskMetrics>) {
    if line.starts_with("Filesystem") {
        return;
    }
    // df -kP columns: Filesystem 1024-blocks Used Available Capacity Mounted on
    let mut iter = line.split_whitespace();
    let Some(fs) = iter.next() else { return };
    let Some(total_k) = iter.next().and_then(|s| s.parse::<u64>().ok()) else {
        return;
    };
    let Some(used_k) = iter.next().and_then(|s| s.parse::<u64>().ok()) else {
        return;
    };
    let Some(avail_k) = iter.next().and_then(|s| s.parse::<u64>().ok()) else {
        return;
    };
    let Some(_cap) = iter.next() else { return };
    let mount_parts: Vec<&str> = iter.collect();
    if mount_parts.is_empty() {
        return;
    }
    let mount = mount_parts.join(" ");

    if total_k == 0 || is_virtual_fs(fs, &mount) {
        return;
    }
    // Deduplicate bind mounts of the same block device (keep first/shortest)
    if fs.starts_with("/dev/") && !seen_devs.insert(fs.to_string()) {
        return;
    }

    let total_bytes = total_k * 1024;
    let used_bytes = used_k * 1024;
    let avail_bytes = avail_k * 1024;
    let pct = if total_bytes > 0 {
        (used_bytes as f64 / total_bytes as f64) * 100.0
    } else {
        0.0
    };
    out.push(DiskMetrics {
        mount,
        device: fs.to_string(),
        fs_type: String::new(),
        total_bytes,
        used_bytes,
        avail_bytes,
        usage_percent: round1(pct.clamp(0.0, 100.0)),
    });
}

fn is_virtual_fs(fs: &str, mount: &str) -> bool {
    let lower_fs = fs.to_ascii_lowercase();
    if matches!(
        lower_fs.as_str(),
        "tmpfs"
            | "devtmpfs"
            | "udev"
            | "none"
            | "overlay"
            | "shm"
            | "cgroup"
            | "nsfs"
            | "efivarfs"
            | "proc"
            | "sysfs"
            | "devpts"
    ) || lower_fs.starts_with("tmpfs")
        || lower_fs.starts_with("squashfs")
        || lower_fs.starts_with("fuse.")
        || lower_fs.starts_with("/dev/loop")
    {
        return true;
    }
    mount == "/dev"
        || mount.starts_with("/dev/")
        || mount == "/run"
        || mount.starts_with("/run/")
        || mount.starts_with("/sys")
        || mount.starts_with("/proc")
        || mount.starts_with("/snap/")
        || mount.starts_with("/boot/efi")
        || mount.starts_with("/var/lib/docker/")
        || mount.starts_with("/var/lib/containerd/")
}

fn is_virtual_net_iface(name: &str) -> bool {
    name.starts_with("veth")
        || name.starts_with("docker")
        || name.starts_with("br-")
        || name.starts_with("virbr")
        || name.starts_with("cni")
        || name.starts_with("flannel")
        || name.starts_with("cali")
        || name.starts_with("kube")
}

fn parse_nvidia_csv(line: &str) -> Option<GpuMetrics> {
    let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
    if parts.len() < 5 {
        return None;
    }
    let index = parts[0].parse::<u32>().ok()?;
    let name = parts[1].to_string();
    let util_percent = parse_opt_f64(parts[2]).unwrap_or(0.0).clamp(0.0, 100.0);
    let mem_used_mb = parse_opt_f64(parts[3]).unwrap_or(0.0);
    let mem_total_mb = parse_opt_f64(parts[4]).unwrap_or(0.0);
    let mem_percent = if mem_total_mb > 0.0 {
        round1((mem_used_mb / mem_total_mb * 100.0).clamp(0.0, 100.0))
    } else {
        0.0
    };
    let temp_c = parts.get(5).and_then(|s| parse_opt_f64(s));
    let power_w = parts.get(6).and_then(|s| parse_opt_f64(s));
    let power_limit_w = parts.get(7).and_then(|s| parse_opt_f64(s));

    Some(GpuMetrics {
        index,
        name,
        vendor: "NVIDIA".to_string(),
        util_percent: round1(util_percent),
        mem_used_mb,
        mem_total_mb,
        mem_percent,
        temp_c,
        power_w,
        power_limit_w,
    })
}

fn parse_amd_line(line: &str) -> Option<GpuMetrics> {
    // AMD|idx|name|busy_pct|vram_used_bytes|vram_total_bytes|temp_millic|power_uw|power_cap_uw
    let parts: Vec<&str> = line.split('|').map(|s| s.trim()).collect();
    if parts.len() < 5 {
        return None;
    }
    let index = parts[0].parse::<u32>().ok()?;
    let name = parts[1].to_string();
    let util_percent = parts[2].parse::<f64>().unwrap_or(0.0).clamp(0.0, 100.0);
    let used_bytes = parts[3].parse::<f64>().unwrap_or(0.0);
    let total_bytes = parts[4].parse::<f64>().unwrap_or(0.0);
    let mem_used_mb = used_bytes / (1024.0 * 1024.0);
    let mem_total_mb = total_bytes / (1024.0 * 1024.0);
    let mem_percent = if mem_total_mb > 0.0 {
        round1((mem_used_mb / mem_total_mb * 100.0).clamp(0.0, 100.0))
    } else {
        0.0
    };
    let temp_c = parts
        .get(5)
        .and_then(|s| s.parse::<f64>().ok())
        .map(|mc| round1(mc / 1000.0));
    let power_w = parts
        .get(6)
        .and_then(|s| s.parse::<f64>().ok())
        .map(|uw| round1(uw / 1_000_000.0));
    let power_limit_w = parts
        .get(7)
        .and_then(|s| s.parse::<f64>().ok())
        .map(|uw| round1(uw / 1_000_000.0));

    Some(GpuMetrics {
        index,
        name,
        vendor: "AMD".to_string(),
        util_percent: round1(util_percent),
        mem_used_mb: round1(mem_used_mb),
        mem_total_mb: round1(mem_total_mb),
        mem_percent,
        temp_c,
        power_w,
        power_limit_w,
    })
}

fn parse_opt_f64(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() || t.contains("N/A") || t.contains("Not Supported") {
        return None;
    }
    t.parse::<f64>().ok()
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn test_linux_static_and_poll_deltas() {
        let static_raw = r#"
HOST=gpu-node-01
OS=Ubuntu 24.04.1 LTS
KERNEL=6.8.0-45-generic
ARCH=x86_64
CORES=32
CPU_MODEL=AMD EPYC 7543P 32-Core Processor
HAS_NVIDIA=1
HAS_AMD=0
"#;
        let st = parse_static_block(static_raw);
        assert_eq!(st.system.hostname, "gpu-node-01");
        assert_eq!(st.system.cpu_cores, 32);
        assert!(st.has_nvidia);
        assert!(!st.has_amd);

        let poll1 = r#"
UPTIME=86400.50
LOAD=1.25 0.90 0.75
CPU=cpu  1000 0 500 8000 500 0 0 0 0 0
---MEM---
MemTotal=65536000 kB
MemFree=10000000 kB
MemAvailable=32768000 kB
SwapTotal=8388608 kB
SwapFree=6291456 kB
---NET---
  lo: 1000 10 0 0 0 0 0 0 1000 10 0 0 0 0 0 0
eth0: 1000000 100 0 0 0 0 0 0 2000000 200 0 0 0 0 0 0
docker0: 500000 50 0 0 0 0 0 0 500000 50 0 0 0 0 0 0
---DISKIO---
nvme0n1 10000 20000
---DF---
Filesystem 1024-blocks Used Available Capacity Mounted on
/dev/nvme0n1p2 500000000 200000000 300000000 40% /
tmpfs 32768000 1000 32767000 1% /dev/shm
---GPU---
NV|0, NVIDIA GeForce RTX 4090, 75, 12288, 24576, 68, 310.5, 450.0
"#;
        let poll2 = r#"
UPTIME=86405.50
LOAD=1.40 0.95 0.76
CPU=cpu  1400 0 600 8500 500 0 0 0 0 0
---MEM---
MemTotal=65536000 kB
MemFree=10000000 kB
MemAvailable=32768000 kB
SwapTotal=8388608 kB
SwapFree=6291456 kB
---NET---
  lo: 2000 10 0 0 0 0 0 0 2000 10 0 0 0 0 0 0
eth0: 6000000 100 0 0 0 0 0 0 4500000 200 0 0 0 0 0 0
docker0: 900000 50 0 0 0 0 0 0 900000 50 0 0 0 0 0 0
---DISKIO---
nvme0n1 30480 40480
---DF---
Filesystem 1024-blocks Used Available Capacity Mounted on
/dev/nvme0n1p2 500000000 200000000 300000000 40% /
tmpfs 32768000 1000 32767000 1% /dev/shm
---GPU---
NV|0, NVIDIA GeForce RTX 4090, 82, 16384, 24576, 71, 355.0, 450.0
"#;
        let mut prev = PrevCounters::default();
        let t0 = Instant::now();
        let _p1 = parse_poll_block(&DetectedOs::Linux, poll1, &mut prev, t0);
        let p2 = parse_poll_block(
            &DetectedOs::Linux,
            poll2,
            &mut prev,
            t0 + Duration::from_secs(5),
        );

        // CPU delta: user +400, sys +100, idle +500 -> total 1000, busy 500 -> 50.0%
        assert!((p2.cpu.usage_percent - 50.0).abs() < 0.2);
        assert!((p2.memory.usage_percent - 50.0).abs() < 0.2);
        assert!((p2.memory.swap_percent - 25.0).abs() < 0.2);
        // Network: eth0 rx +5,000,000 / 5s = 1,000,000 B/s (docker0 excluded from total)
        assert!((p2.network.total_rx_bytes_per_sec - 1_000_000.0).abs() < 1.0);
        assert!((p2.network.total_tx_bytes_per_sec - 500_000.0).abs() < 1.0);
        // Disk: tmpfs filtered out, only / kept
        assert_eq!(p2.disks.len(), 1);
        assert_eq!(p2.disks[0].mount, "/");
        assert!((p2.disks[0].usage_percent - 40.0).abs() < 0.2);
        // Disk IO: 20480 sectors * 512 / 5s = 2,097,152 B/s
        assert!((p2.disk_io.read_bytes_per_sec - 2_097_152.0).abs() < 1.0);
        // GPU
        assert_eq!(p2.gpus.len(), 1);
        assert_eq!(p2.gpus[0].util_percent, 82.0);
        assert_eq!(p2.gpus[0].temp_c, Some(71.0));
    }

    #[test]
    fn test_windows_poll_deltas() {
        let poll1 = r#"
UPTIME=3600
WINCPU=10000 15000 5000
WINMEM=17179869184 8589934592 21474836480 12884901888
---DISKIO---
WINIO=1048576 524288
---DF---
WINDRV|C:\|NTFS|100000000000|60000000000|40000000000
---NET---
WINNET|Ethernet|1000000|500000
---GPU---
"#;
        let poll2 = r#"
UPTIME=3605
WINCPU=15000 22000 8000
WINMEM=17179869184 4294967296 21474836480 8589934592
---DISKIO---
WINIO=2097152 1048576
---DF---
WINDRV|C:\|NTFS|100000000000|60000000000|40000000000
---NET---
WINNET|Ethernet|6000000|3000000
---GPU---
"#;
        let mut prev = PrevCounters::default();
        let t0 = Instant::now();
        let _ = parse_poll_block(&DetectedOs::Windows, poll1, &mut prev, t0);
        let p2 = parse_poll_block(
            &DetectedOs::Windows,
            poll2,
            &mut prev,
            t0 + Duration::from_secs(5),
        );
        // di=5000, dk=7000 (sys=2000), du=3000 -> total=10000, busy=5000 -> 50.0%
        assert!((p2.cpu.usage_percent - 50.0).abs() < 0.2);
        assert!((p2.memory.usage_percent - 75.0).abs() < 0.2);
        assert_eq!(p2.disks.len(), 1);
        assert_eq!(p2.disks[0].mount, "C:\\");
        assert!((p2.network.total_rx_bytes_per_sec - 1_000_000.0).abs() < 1.0);
        assert!((p2.disk_io.read_bytes_per_sec - 2_097_152.0).abs() < 1.0);
    }
}
