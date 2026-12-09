export interface ChromeStatus {
  running: boolean;
  version: string | null;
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

export async function quitChromify(): Promise<void> {
  if (!isTauri()) return;
  await invoke("quit_app");
}
