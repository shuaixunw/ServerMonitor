export function formatBytes(bytes: number, decimals = 1): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB", "PB"];
  let idx = 0;
  let val = bytes;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx++;
  }
  const d = idx === 0 ? 0 : val >= 100 ? 0 : decimals;
  return `${val.toFixed(d)} ${units[idx]}`;
}

export function formatSpeed(bps: number): string {
  if (!Number.isFinite(bps) || bps < 1) return "0 B/s";
  const units = ["B/s", "KB/s", "MB/s", "GB/s"];
  let idx = 0;
  let val = bps;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx++;
  }
  const d = idx === 0 ? 0 : val >= 100 ? 0 : val >= 10 ? 1 : 2;
  return `${val.toFixed(d)} ${units[idx]}`;
}

export function formatVramPair(usedMb: number, totalMb: number): string {
  if (totalMb >= 1024) {
    return `${(usedMb / 1024).toFixed(1)} / ${(totalMb / 1024).toFixed(1)} GB`;
  }
  return `${Math.round(usedMb)} / ${Math.round(totalMb)} MB`;
}

export function formatUptime(secs: number): string {
  if (!Number.isFinite(secs) || secs <= 0) return "--";
  const days = Math.floor(secs / 86400);
  const hours = Math.floor((secs % 86400) / 3600);
  const mins = Math.floor((secs % 3600) / 60);
  if (days > 0) return `${days}天 ${hours}小时`;
  if (hours > 0) return `${hours}小时 ${mins}分`;
  return `${Math.max(1, mins)}分钟`;
}

export function formatAgo(tsMs: number, nowMs: number): string {
  if (!tsMs) return "--";
  const diffSec = Math.max(0, Math.floor((nowMs - tsMs) / 1000));
  if (diffSec <= 2) return "刚刚";
  if (diffSec < 60) return `${diffSec}秒前`;
  const mins = Math.floor(diffSec / 60);
  if (mins < 60) return `${mins}分钟前`;
  return `${Math.floor(mins / 60)}小时前`;
}

export type UsageLevel = "ok" | "warn" | "crit";

export function getUsageLevel(pct: number): UsageLevel {
  if (pct >= 85) return "crit";
  if (pct >= 65) return "warn";
  return "ok";
}

export function getUsageColor(pct: number, accent?: string): string {
  if (pct >= 85) return "#f43f5e";
  if (pct >= 65) return "#f59e0b";
  return accent ?? "#10b981";
}
