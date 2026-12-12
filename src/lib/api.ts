export interface ChromeStatus {
  running: boolean;
  version: string | null;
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

export async function launchTestProfile(): Promise<string> {
  if (!isTauri()) throw new Error("Test profiles are available in the desktop app.");
  return invoke<string>("launch_test_profile");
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

export async function getCacheStatus(): Promise<CacheStatus> {
  if (!isTauri()) {
    return { chromeFound: false, profileCount: 0, running: false, categories: [], profileName: "" };
  }
  return invoke<CacheStatus>("cache_status");
}

export async function cleanCache(ids: string[]): Promise<CacheStatus> {
  if (!isTauri()) throw new Error("Cache cleanup is available in the desktop app.");
  return invoke<CacheStatus>("clean_cache", { ids });
}

export async function resetAll(): Promise<ResetOutcome> {
  if (!isTauri()) throw new Error("Reset is available in the desktop app.");
  return invoke<ResetOutcome>("reset_all");
}

export async function getBangs(): Promise<BangsStatus> {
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
  return invoke<BangsStatus>("bangs_status");
}

export async function addBang(
  shortName: string,
  name: string,
  url: string,
): Promise<BangsStatus> {
  if (!isTauri()) throw new Error("Search engines are available in the desktop app.");
  return invoke<BangsStatus>("bangs_add_custom", { shortName, name, url });
}

export async function applyBangs(ids: string[]): Promise<BangsStatus> {
  if (!isTauri()) throw new Error("Search engines are available in the desktop app.");
  return invoke<BangsStatus>("bangs_apply", { ids });
}

export async function resetBangs(): Promise<BangsStatus> {
  if (!isTauri()) throw new Error("Search engines are available in the desktop app.");
  return invoke<BangsStatus>("bangs_reset");
}

export async function restoreMissingBangs(): Promise<BangsStatus> {
  if (!isTauri()) throw new Error("Search engines are available in the desktop app.");
  return invoke<BangsStatus>("bangs_restore_missing");
}

export async function getSyncAgent(): Promise<boolean> {
  if (!isTauri()) return false;
  return invoke<boolean>("sync_agent_status");
}

export async function setSyncAgent(enabled: boolean): Promise<boolean> {
  if (!isTauri()) throw new Error("The background check is available in the desktop app.");
  return invoke<boolean>("set_sync_agent", { enabled });
}
