import {
  getChromeStatus,
  getSystemLocale,
  launchTestProfile,
  restartChrome,
  type ChromeStatus,
} from "./lib/api.js";
import {
  interpolate,
  languageFromTag,
  resolveLanguage,
  translate,
  type Language,
  type TranslationKey,
} from "./i18n/index.js";
import { localeDisplayName } from "./i18n/locale-name.js";

type BusyAction = "restart" | "test" | null;
type ToastTone = "info" | "success" | "error";

const LANGUAGE_KEY = "chromify.language";
const POLL_INTERVAL_MS = 5_000;
const APP_VERSION = "0.1.0";

const appRoot = document.querySelector<HTMLDivElement>("#app");
if (!appRoot) throw new Error("Missing #app root");

let language: Language = "en";
let systemLocale = "—";
let chrome: ChromeStatus | null = null;
let lastChecked: Date | null = null;
let busy: BusyAction = null;
let statusTimer: number | undefined;
let toastTimer: number | undefined;

const iconPaths = {
  refresh:
    '<path d="M20 11a8.1 8.1 0 0 0-15.5-2M4 4v5h5"/><path d="M4 13a8.1 8.1 0 0 0 15.5 2M20 20v-5h-5"/>',
  check: '<path d="m5 12 4 4L19 6"/>',
} as const;

function icon(name: keyof typeof iconPaths, size = 16): string {
  return `<svg class="icon" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${iconPaths[name]}</svg>`;
}

const t = (key: TranslationKey): string => translate(language, key);

function readStoredLanguage(): Language | null {
  try {
    return languageFromTag(localStorage.getItem(LANGUAGE_KEY));
  } catch {
    return null;
  }
}

function storeLanguage(next: Language): void {
  try {
    localStorage.setItem(LANGUAGE_KEY, next);
  } catch {
    // Language still changes for this session if storage is unavailable.
  }
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function timeLabel(date: Date): string {
  return date.toLocaleTimeString(language === "ru" ? "ru-RU" : "en-US", {
    hour: "2-digit",
    minute: "2-digit",
  });
}

function template(): string {
  return `
    <header class="titlebar" data-tauri-drag-region>
      <div class="titlebar__identity" data-tauri-drag-region>
        <img class="app-icon" src="/public/chromify-icon.png" alt="" draggable="false" />
        <span class="app-name">Chromify</span>
        <span class="titlebar__separator" aria-hidden="true"></span>
        <div class="chrome-indicator" id="header-status" data-state="checking" aria-live="polite">
          <span class="chrome-indicator__dot" aria-hidden="true"></span>
          <span id="header-status-text" data-i18n="titlebar.checking"></span>
        </div>
      </div>

      <div class="titlebar__controls">
        <div class="lang-switch" role="group" data-i18n-aria="titlebar.language">
          <button class="lang-switch__button" type="button" data-lang="en" aria-pressed="false">EN</button>
          <button class="lang-switch__button" type="button" data-lang="ru" aria-pressed="false">RU</button>
        </div>
      </div>
    </header>

    <main class="settings">
      <div class="settings-grid">
        <section class="glass group group--chrome">
          <div class="group-header">
            <h2 data-i18n="chrome.title"></h2>
            <button class="icon-button" id="refresh-status" type="button" data-i18n-aria="chrome.refresh" title="">
              ${icon("refresh", 15)}
            </button>
          </div>

          <div class="group-meta" aria-live="polite">
            <span id="chrome-version" data-i18n="common.notAvailable"></span>
            <span class="separator" aria-hidden="true">·</span>
            <span id="last-checked" data-i18n="titlebar.checking"></span>
          </div>

          <div class="group-body">
            <div class="setting-row">
              <div class="setting-row__text">
                <span class="setting-title" id="restart-title" data-i18n="chrome.restart"></span>
                <span class="setting-meta" data-i18n="chrome.restartMeta"></span>
              </div>
              <button class="button button--primary" id="restart-chrome" type="button">
                <span class="button__label" id="restart-label" data-i18n="chrome.restartAction"></span>
              </button>
            </div>

            <div class="setting-row">
              <div class="setting-row__text">
                <span class="setting-title" data-i18n="chrome.testProfile"></span>
                <span class="setting-meta" data-i18n="chrome.testProfileMeta"></span>
              </div>
              <button class="button" id="test-profile" type="button">
                <span class="button__label" id="test-label" data-i18n="chrome.testProfileAction"></span>
              </button>
            </div>
          </div>
        </section>

        <aside class="glass group group--general">
          <div class="group-header">
            <h2 data-i18n="settings.general"></h2>
          </div>

          <div class="group-body">
            <div class="setting-row">
              <span class="setting-title" data-i18n="settings.version"></span>
              <span class="setting-value">${APP_VERSION}</span>
            </div>
            <div class="setting-row">
              <span class="setting-title" data-i18n="language.systemLocale"></span>
              <span class="setting-value" id="locale-value">—</span>
            </div>
            <div class="setting-row">
              <span class="setting-title" data-i18n="settings.backgroundProcess"></span>
              <span class="setting-value" data-i18n="settings.none"></span>
            </div>
          </div>
        </aside>
      </div>
    </main>

    <div class="toast" id="toast" role="status" aria-live="polite">
      <span class="toast__dot" aria-hidden="true"></span>
      <span class="toast__message" id="toast-message"></span>
      ${icon("check", 14)}
    </div>
  `;
}

function applyLanguage(): void {
  document.documentElement.lang = language;

  for (const element of document.querySelectorAll<HTMLElement>("[data-i18n]")) {
    const key = element.dataset.i18n as TranslationKey | undefined;
    if (key) element.textContent = t(key);
  }
  for (const element of document.querySelectorAll<HTMLElement>("[data-i18n-aria]")) {
    const key = element.dataset.i18nAria as TranslationKey | undefined;
    if (key) element.setAttribute("aria-label", t(key));
  }
  for (const button of document.querySelectorAll<HTMLButtonElement>("[data-lang]")) {
    const active = button.dataset.lang === language;
    button.classList.toggle("is-active", active);
    button.setAttribute("aria-pressed", String(active));
  }

  const refresh = document.querySelector<HTMLButtonElement>("#refresh-status");
  if (refresh) refresh.title = t("chrome.refresh");

  renderStatus();
}

function renderStatus(): void {
  const header = document.querySelector<HTMLElement>("#header-status");
  const headerText = document.querySelector<HTMLElement>("#header-status-text");
  const restartTitle = document.querySelector<HTMLElement>("#restart-title");
  const version = document.querySelector<HTMLElement>("#chrome-version");
  const checked = document.querySelector<HTMLElement>("#last-checked");

  const checking = chrome === null;
  const running = chrome?.running ?? false;
  const state = checking ? "checking" : running ? "running" : "closed";

  if (header) header.dataset.state = state;

  if (headerText) {
    headerText.textContent = t(
      checking
        ? "titlebar.checking"
        : running
          ? "titlebar.chromeRunning"
          : "titlebar.chromeClosed",
    );
  }

  if (restartTitle) {
    restartTitle.textContent = t(running || checking ? "chrome.restart" : "chrome.open");
  }

  if (version) {
    version.textContent = chrome?.version
      ? interpolate(t("chrome.available"), { version: chrome.version })
      : t("chrome.notDetected");
  }

  if (checked) {
    checked.textContent = lastChecked
      ? interpolate(t("chrome.lastChecked"), { time: timeLabel(lastChecked) })
      : t("titlebar.checking");
  }

  const restartLabel = document.querySelector<HTMLElement>("#restart-label");
  if (restartLabel) {
    restartLabel.textContent =
      busy === "restart"
        ? t(running ? "chrome.restarting" : "chrome.opening")
        : t(running ? "chrome.restartAction" : "chrome.openAction");
  }

  const testLabel = document.querySelector<HTMLElement>("#test-label");
  if (testLabel) {
    testLabel.textContent =
      busy === "test" ? t("chrome.launchingTest") : t("chrome.testProfileAction");
  }

  const restartButton = document.querySelector<HTMLButtonElement>("#restart-chrome");
  const testButton = document.querySelector<HTMLButtonElement>("#test-profile");
  if (restartButton) {
    restartButton.disabled = busy !== null;
    restartButton.classList.toggle("is-busy", busy === "restart");
  }
  if (testButton) {
    testButton.disabled = busy !== null;
    testButton.classList.toggle("is-busy", busy === "test");
  }

  if (busy) {
    const activeButton = busy === "restart" ? restartButton : testButton;
    if (activeButton && !activeButton.querySelector(".spinner")) {
      const spinner = document.createElement("span");
      spinner.className = "spinner";
      spinner.setAttribute("aria-hidden", "true");
      activeButton.prepend(spinner);
    }
  } else {
    for (const spinner of document.querySelectorAll(".spinner")) spinner.remove();
  }
}

function updateLocale(): void {
  const value = document.querySelector<HTMLElement>("#locale-value");
  if (!value) return;
  value.textContent = localeDisplayName(systemLocale, language);
  value.title = systemLocale;
}

function showToast(message: string, tone: ToastTone = "info"): void {
  const toast = document.querySelector<HTMLElement>("#toast");
  const text = document.querySelector<HTMLElement>("#toast-message");
  if (!toast || !text) return;

  text.textContent = message;
  toast.classList.remove("is-visible", "is-success", "is-error", "is-info");
  void toast.offsetWidth;
  toast.classList.add("is-visible", `is-${tone}`);

  window.clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => toast.classList.remove("is-visible"), 4_000);
}

async function refreshChrome(manual = false): Promise<void> {
  const button = document.querySelector<HTMLButtonElement>("#refresh-status");
  button?.classList.add("is-spinning");
  try {
    chrome = await getChromeStatus();
    lastChecked = new Date();
    renderStatus();
    if (manual) showToast(t("toast.statusUpdated"), "success");
  } catch (error) {
    if (manual) {
      showToast(interpolate(t("chrome.actionError"), { error: errorMessage(error) }), "error");
    }
  } finally {
    button?.classList.remove("is-spinning");
  }
}

async function handleRestart(): Promise<void> {
  if (busy) return;
  busy = "restart";
  renderStatus();
  showToast(t("toast.restarting"), "info");
  try {
    chrome = await restartChrome();
    lastChecked = new Date();
    showToast(t("toast.restarted"), "success");
  } catch (error) {
    showToast(interpolate(t("chrome.actionError"), { error: errorMessage(error) }), "error");
  } finally {
    busy = null;
    renderStatus();
  }
}

async function handleTestProfile(): Promise<void> {
  if (busy) return;
  busy = "test";
  renderStatus();
  try {
    await launchTestProfile();
    showToast(t("toast.testOpened"), "success");
    await refreshChrome();
  } catch (error) {
    showToast(interpolate(t("chrome.actionError"), { error: errorMessage(error) }), "error");
  } finally {
    busy = null;
    renderStatus();
  }
}

function switchLanguage(next: Language, announce = true): void {
  if (next === language) return;
  language = next;
  storeLanguage(next);
  applyLanguage();
  updateLocale();
  if (announce) showToast(t("toast.languageChanged"), "success");
}

function bindEvents(): void {
  for (const button of document.querySelectorAll<HTMLButtonElement>("[data-lang]")) {
    button.addEventListener("click", () => {
      const next = button.dataset.lang;
      if (next === "en" || next === "ru") switchLanguage(next);
    });
  }

  document.querySelector<HTMLButtonElement>("#refresh-status")?.addEventListener("click", () => {
    void refreshChrome(true);
  });
  document.querySelector<HTMLButtonElement>("#restart-chrome")?.addEventListener("click", () => {
    void handleRestart();
  });
  document.querySelector<HTMLButtonElement>("#test-profile")?.addEventListener("click", () => {
    void handleTestProfile();
  });

  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "visible") void refreshChrome();
  });
}

async function boot(): Promise<void> {
  const stored = readStoredLanguage();
  systemLocale = await getSystemLocale();
  language = stored ?? resolveLanguage(systemLocale);

  appRoot!.innerHTML = template();
  bindEvents();
  applyLanguage();
  updateLocale();
  document.documentElement.classList.add("is-ready");

  await refreshChrome();
  statusTimer = window.setInterval(() => {
    if (document.visibilityState === "visible") void refreshChrome();
  }, POLL_INTERVAL_MS);

  window.addEventListener("beforeunload", () => {
    if (statusTimer) window.clearInterval(statusTimer);
  });
}

void boot();
