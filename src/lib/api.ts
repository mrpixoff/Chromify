export interface ChromeStatus {
  running: boolean;
  version: string | null;
}

export interface ProfileInfo {
  dir: string;
  name: string;
  active: boolean;
}

export interface PermissionEntry {
  permission: string;
  domain: string;
  pattern: string;
}

export interface PermissionsStatus {
  permissions: PermissionEntry[];
  chromeRunning: boolean;
  profileName: string;
  backupAvailable: boolean;
}

export interface GoogleAgent {
  label: string;
  fileName: string;
  active: boolean;
}

export interface GoogleAgentsStatus {
  agents: GoogleAgent[];
  activeCount: number;
  disabledCount: number;
}

export interface IconPreview {
  dataUrl: string;
  fileName: string;
}

export interface IconStatus {
  chromeFound: boolean;
  customActive: boolean;
  canRestore: boolean;
  currentIcon: string | null;
  nativeIcon: string | null;
}

export interface DockIcons {
  finder: string;
  safari: string;
}

export interface TweakState {
  id: string;
  category: string;
  enabled: boolean;
}

export interface PolicyStatus {
  tweaks: TweakState[];
  backupAvailable: boolean;
}

export type ResourceMode = "off" | "auto" | "eco" | "max";

export interface ResourceModeStatus {
  mode: ResourceMode;
}

export interface CacheCategory {
  id: string;
  bytes: number;
}

export interface CacheStatus {
  chromeFound: boolean;
  profileCount: number;
  running: boolean;
  categories: CacheCategory[];
  profileName: string;
}

export interface IconFallback {
  path: string;
  message: string;
}

export interface ResetOutcome {
  policies: PolicyStatus;
  iconRestored: boolean;
  bangsCleared: boolean;
  agentRemoved: boolean;
  googleAgentsRestored: boolean;
}

export interface BangState {
  id: string;
  keyword: string;
  name: string;
  url: string;
  builtin: boolean;
  selected: boolean;
}

export interface BangsStatus {
  bangs: BangState[];
  chromeRunning: boolean;
  backupAvailable: boolean;
  managedCount: number;
  profileName: string;
  missingCount: number;
  missingKeywords: string[];
}

export interface BackupStatus {
  preferencesAvailable: boolean;
  webDataAvailable: boolean;
  chromeRunning: boolean;
  profileName: string;
}

export interface RestoreOutcome {
  preferencesRestored: boolean;
  webDataRestored: boolean;
  safetyBackup: string | null;
}

interface TauriInternals {
  invoke<T>(command: string, args?: Record<string, unknown>): Promise<T>;
}

declare global {
  interface Window {
    __TAURI_INTERNALS__?: TauriInternals;
  }
}

function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  const internals = window.__TAURI_INTERNALS__;
  if (!internals) {
    return Promise.reject(new Error("Chromify desktop bridge is unavailable."));
  }
  return internals.invoke<T>(command, args);
}

function browserLocale(): string {
  return typeof navigator === "undefined" ? "en_US" : navigator.language;
}

export async function getSystemLocale(): Promise<string> {
  if (!isTauri()) return browserLocale();
  try {
    return await invoke<string>("system_locale");
  } catch {
    return browserLocale();
  }
}

export async function getChromeStatus(): Promise<ChromeStatus> {
  if (!isTauri()) return { running: false, version: null };
  return invoke<ChromeStatus>("chrome_status");
}

export async function restartChrome(): Promise<ChromeStatus> {
  if (!isTauri()) throw new Error("Chrome controls are available in the desktop app.");
  return invoke<ChromeStatus>("restart_chrome");
}

export async function launchEphemeralWindow(): Promise<string> {
  if (!isTauri()) throw new Error("Ephemeral windows are available in the desktop app.");
  return invoke<string>("launch_ephemeral_window");
}

/**
 * Kept for the existing UI: the old “Test profile” button now opens the
 * isolated one-off window whose folder is deleted when Chrome closes.
 */
export async function launchTestProfile(): Promise<string> {
  return launchEphemeralWindow();
}

export async function getProfiles(): Promise<ProfileInfo[]> {
  if (!isTauri()) return [];
  return invoke<ProfileInfo[]>("profiles_list");
}

export async function getIconStatus(): Promise<IconStatus> {
  if (!isTauri()) {
    return {
      chromeFound: false,
      customActive: false,
      canRestore: false,
      currentIcon: null,
      nativeIcon: null,
    };
  }
  return invoke<IconStatus>("icon_status");
}

export async function getDockIcons(): Promise<DockIcons> {
  if (!isTauri()) return { finder: "", safari: "" };
  return invoke<DockIcons>("dock_icons");
}

export async function previewIcon(fileName: string, dataBase64: string): Promise<IconPreview> {
  if (!isTauri()) throw new Error("Icons are available in the desktop app.");
  return invoke<IconPreview>("preview_icon", { fileName, dataBase64 });
}

export async function applyIcon(): Promise<IconStatus> {
  if (!isTauri()) throw new Error("Icons are available in the desktop app.");
  return invoke<IconStatus>("apply_icon");
}

export async function restoreIcon(): Promise<IconStatus> {
  if (!isTauri()) throw new Error("Icons are available in the desktop app.");
  return invoke<IconStatus>("restore_icon");
}

export async function iconFallback(): Promise<IconFallback> {
  if (!isTauri()) throw new Error("Icons are available in the desktop app.");
  return invoke<IconFallback>("icon_fallback");
}

export async function getPolicies(): Promise<PolicyStatus> {
  if (!isTauri()) return { tweaks: [], backupAvailable: false };
  return invoke<PolicyStatus>("policies_status");
}

export async function setPolicy(id: string, enabled: boolean): Promise<PolicyStatus> {
  if (!isTauri()) throw new Error("Chrome tweaks are available in the desktop app.");
  return invoke<PolicyStatus>("set_policy", { id, enabled });
}

export async function getResourceMode(): Promise<ResourceModeStatus> {
  if (!isTauri()) return { mode: "off" };
  return invoke<ResourceModeStatus>("resource_mode_status");
}

export async function setResourceMode(mode: ResourceMode): Promise<ResourceModeStatus> {
  if (!isTauri()) throw new Error("Resource modes are available in the desktop app.");
  return invoke<ResourceModeStatus>("set_resource_mode", { mode });
}

export async function getCacheStatus(profileDir?: string): Promise<CacheStatus> {
  if (!isTauri()) {
    return { chromeFound: false, profileCount: 0, running: false, categories: [], profileName: "" };
  }
  return invoke<CacheStatus>("cache_status", { profileDir });
}

export async function cleanCache(ids: string[], profileDir?: string): Promise<CacheStatus> {
  if (!isTauri()) throw new Error("Cache cleanup is available in the desktop app.");
  return invoke<CacheStatus>("clean_cache", { ids, profileDir });
}

export async function resetAll(): Promise<ResetOutcome> {
  if (!isTauri()) throw new Error("Reset is available in the desktop app.");
  return invoke<ResetOutcome>("reset_all");
}

export async function getBangs(profileDir?: string): Promise<BangsStatus> {
  if (!isTauri()) {
    return {
      bangs: [],
      chromeRunning: false,
      backupAvailable: false,
      managedCount: 0,
      profileName: "",
      missingCount: 0,
      missingKeywords: [],
    };
  }
  return invoke<BangsStatus>("bangs_status", { profileDir });
}

export async function addBang(
  shortName: string,
  name: string,
  url: string,
  profileDir?: string,
): Promise<BangsStatus> {
  if (!isTauri()) throw new Error("Search engines are available in the desktop app.");
  return invoke<BangsStatus>("bangs_add_custom", { shortName, name, url, profileDir });
}

export async function applyBangs(ids: string[], profileDir?: string): Promise<BangsStatus> {
  if (!isTauri()) throw new Error("Search engines are available in the desktop app.");
  return invoke<BangsStatus>("bangs_apply", { ids, profileDir });
}

export async function resetBangs(profileDir?: string): Promise<BangsStatus> {
  if (!isTauri()) throw new Error("Search engines are available in the desktop app.");
  return invoke<BangsStatus>("bangs_reset", { profileDir });
}

export async function restoreMissingBangs(profileDir?: string): Promise<BangsStatus> {
  if (!isTauri()) throw new Error("Search engines are available in the desktop app.");
  return invoke<BangsStatus>("bangs_restore_missing", { profileDir });
}

export async function editBang(
  id: string,
  shortName: string,
  name: string,
  url: string,
  profileDir?: string,
): Promise<BangsStatus> {
  if (!isTauri()) throw new Error("Search engines are available in the desktop app.");
  return invoke<BangsStatus>("bangs_edit", { id, shortName, name, url, profileDir });
}

export async function deleteCustomBang(id: string, profileDir?: string): Promise<BangsStatus> {
  if (!isTauri()) throw new Error("Search engines are available in the desktop app.");
  return invoke<BangsStatus>("bangs_delete_custom", { id, profileDir });
}

export async function exportBangs(profileDir?: string): Promise<string> {
  if (!isTauri()) throw new Error("Search engines are available in the desktop app.");
  return invoke<string>("bangs_export", { profileDir });
}

export async function importBangs(json: string, profileDir?: string): Promise<BangsStatus> {
  if (!isTauri()) throw new Error("Search engines are available in the desktop app.");
  return invoke<BangsStatus>("bangs_import", { json, profileDir });
}

export async function getPermissions(profileDir?: string): Promise<PermissionsStatus> {
  if (!isTauri()) {
    return {
      permissions: [],
      chromeRunning: false,
      profileName: "",
      backupAvailable: false,
    };
  }
  return invoke<PermissionsStatus>("permissions_status", { profileDir });
}

export async function revokePermission(
  permission: string,
  pattern: string,
  profileDir?: string,
): Promise<PermissionsStatus> {
  if (!isTauri()) throw new Error("Site permissions are available in the desktop app.");
  return invoke<PermissionsStatus>("permissions_revoke", { permission, pattern, profileDir });
}

export async function resetPermissions(profileDir?: string): Promise<PermissionsStatus> {
  if (!isTauri()) throw new Error("Site permissions are available in the desktop app.");
  return invoke<PermissionsStatus>("permissions_reset", { profileDir });
}

export async function getBackupStatus(profileDir?: string): Promise<BackupStatus> {
  if (!isTauri()) {
    return {
      preferencesAvailable: false,
      webDataAvailable: false,
      chromeRunning: false,
      profileName: "",
    };
  }
  return invoke<BackupStatus>("backup_status", { profileDir });
}

export async function restoreFromBackup(profileDir?: string): Promise<RestoreOutcome> {
  if (!isTauri()) throw new Error("Backups are available in the desktop app.");
  return invoke<RestoreOutcome>("restore_from_backup", { profileDir });
}

export async function getGoogleAgents(): Promise<GoogleAgentsStatus> {
  if (!isTauri()) return { agents: [], activeCount: 0, disabledCount: 0 };
  return invoke<GoogleAgentsStatus>("google_agents_status");
}

export async function setGoogleAgents(enabled: boolean): Promise<GoogleAgentsStatus> {
  if (!isTauri()) throw new Error("Google background agents are available in the desktop app.");
  return invoke<GoogleAgentsStatus>("set_google_agents", { enabled });
}

export async function getSyncAgent(): Promise<boolean> {
  if (!isTauri()) return false;
  return invoke<boolean>("sync_agent_status");
}

export async function setSyncAgent(enabled: boolean): Promise<boolean> {
  if (!isTauri()) throw new Error("The background check is available in the desktop app.");
  return invoke<boolean>("set_sync_agent", { enabled });
}
