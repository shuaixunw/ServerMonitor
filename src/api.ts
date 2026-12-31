import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  AppConfigView,
  AppSettings,
  ServerConfigInput,
  ServerMetricsSnapshot,
  SshConfigEntry,
  TestConnectionResult,
} from "./types";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function getAppConfig(): Promise<AppConfigView> {
  return invoke<AppConfigView>("get_app_config");
}

export async function getConfigPath(): Promise<string> {
  return invoke<string>("get_config_path");
}

export async function getDefaultSshDir(): Promise<string | null> {
  return invoke<string | null>("get_default_ssh_dir");
}

export async function getAllSnapshots(): Promise<ServerMetricsSnapshot[]> {
  return invoke<ServerMetricsSnapshot[]>("get_all_snapshots");
}

export async function saveServer(
  input: ServerConfigInput
): Promise<AppConfigView> {
  return invoke<AppConfigView>("save_server", { input });
}

export async function deleteServer(serverId: string): Promise<AppConfigView> {
  return invoke<AppConfigView>("delete_server", { serverId });
}

export async function toggleServer(
  serverId: string,
  enabled: boolean
): Promise<AppConfigView> {
  return invoke<AppConfigView>("toggle_server", { serverId, enabled });
}

export async function reorderServers(
  orderedIds: string[]
): Promise<AppConfigView> {
  return invoke<AppConfigView>("reorder_servers", { orderedIds });
}

export async function updateSettings(
  settings: AppSettings
): Promise<AppSettings> {
  return invoke<AppSettings>("update_settings", { settings });
}

export async function hideToTray(): Promise<void> {
  return invoke<void>("hide_to_tray");
}

export async function refreshAllNow(): Promise<void> {
  return invoke<void>("refresh_all_now");
}

export async function testConnection(
  input: ServerConfigInput
): Promise<TestConnectionResult> {
  return invoke<TestConnectionResult>("test_connection", { input });
}

export async function listSshConfigEntries(): Promise<SshConfigEntry[]> {
  return invoke<SshConfigEntry[]>("list_ssh_config_entries");
}

export async function pickPrivateKeyFile(
  defaultDir?: string | null
): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const selected = await open({
    title: "选择 SSH 私钥文件",
    multiple: false,
    directory: false,
    defaultPath: defaultDir ?? undefined,
  });
  if (typeof selected === "string") return selected;
  return null;
}

export async function onMetricsUpdate(
  cb: (snap: ServerMetricsSnapshot) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<ServerMetricsSnapshot>("metrics:update", (ev) => {
    cb(ev.payload);
  });
}

export async function onSettingsUpdated(
  cb: (settings: AppSettings) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<AppSettings>("settings:updated", (ev) => {
    cb(ev.payload);
  });
}
