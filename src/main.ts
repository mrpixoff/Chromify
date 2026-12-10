import {
  applyIcon,
  cleanCache,
  getCacheStatus,
  getChromeStatus,
  getDockIcons,
  getIconStatus,
  getPolicies,
  getSystemLocale,
  launchTestProfile,
  previewIcon,
  previewPresetIcon,
  resetAll,
  restartChrome,
  restoreIcon,
  setPolicy,
  type CacheStatus,
  type ChromeStatus,
  type IconPreview,
  type IconStatus,
  type PolicyStatus,
} from "./lib/api.js";
import {
  interpolate,
  languageFromTag,
  resolveLanguage,
  translate,
  type Language,
  type TranslationKey,
} from "./i18n/index.js";

type BusyAction = "restart" | "test" | null;
type IconBusyAction = "preview" | "apply" | "restore" | null;
type ToastTone = "info" | "success" | "error";

interface TweakMeta {
  id: string;
  title: TranslationKey;
  meta: TranslationKey;
}

const INTERFACE_TWEAKS: TweakMeta[] = [
  { id: "lens", title: "tweaks.lens", meta: "tweaks.lensMeta" },
  { id: "sideSearch", title: "tweaks.sideSearch", meta: "tweaks.sideSearchMeta" },
  { id: "ntpCards", title: "tweaks.ntpCards", meta: "tweaks.ntpCardsMeta" },
  { id: "passwordPrompts", title: "tweaks.passwordPrompts", meta: "tweaks.passwordPromptsMeta" },
];

const PRIVACY_TWEAKS: TweakMeta[] = [
  { id: "backgroundMode", title: "tweaks.backgroundMode", meta: "tweaks.backgroundModeMeta" },
  { id: "metrics", title: "tweaks.metrics", meta: "tweaks.metricsMeta" },
  { id: "browserSignin", title: "tweaks.browserSignin", meta: "tweaks.browserSigninMeta" },
  { id: "keystone", title: "tweaks.keystone", meta: "tweaks.keystoneMeta" },
];

const CACHE_ROWS: { id: string; title: TranslationKey; meta: TranslationKey }[] = [
  { id: "cache", title: "cache.cache", meta: "cache.cacheMeta" },
  { id: "serviceWorker", title: "cache.serviceWorker", meta: "cache.serviceWorkerMeta" },
];

const LANGUAGE_KEY = "chromify.language";
const POLL_INTERVAL_MS = 5_000;
const MAX_ICON_BYTES = 30 * 1024 * 1024;
const ICON_EXTENSIONS = new Set(["png", "jpg", "jpeg", "webp", "icns"]);

const appRoot = document.querySelector<HTMLDivElement>("#app");
if (!appRoot) throw new Error("Missing #app root");

let language: Language = "en";
let systemLocale = "—";
let chrome: ChromeStatus | null = null;
let lastChecked: Date | null = null;
let busy: BusyAction = null;
let iconStatus: IconStatus | null = null;
let pendingPreview: IconPreview | null = null;
let iconBusy: IconBusyAction = null;
let policies: PolicyStatus | null = null;
let cacheStatus: CacheStatus | null = null;
let policyBusy: string | null = null;
let cacheBusy = false;
let resetBusy = false;
let selectedCache = new Set<string>(["cache", "serviceWorker"]);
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

function tweakRow(item: TweakMeta): string {
  return `
          <div class="setting-row">
            <div class="setting-row__text">
              <span class="setting-title" data-i18n="${item.title}"></span>
              <span class="setting-meta" data-i18n="${item.meta}"></span>
            </div>
            <button
              class="switch"
              type="button"
              role="switch"
              aria-checked="false"
              data-tweak="${item.id}"
              data-i18n-aria="${item.title}"
            >
              <span class="switch__knob" aria-hidden="true"></span>
            </button>
          </div>`;
}

function tweakRows(items: TweakMeta[]): string {
  return items.map(tweakRow).join("");
}

function formatBytes(bytes: number): string {
  if (!bytes) return "0 MB";
  const mb = bytes / (1024 * 1024);
  if (mb < 1) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  if (mb < 1024) return `${mb.toFixed(mb < 10 ? 1 : 0)} MB`;
  return `${(mb / 1024).toFixed(2)} GB`;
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
        <button class="button button--primary titlebar__action" id="restart-chrome" type="button">
          <span class="button__label" id="restart-label" data-i18n="chrome.restartAction"></span>
        </button>
        <div class="lang-switch" role="group" data-i18n-aria="titlebar.language">
          <button class="lang-switch__button" type="button" data-lang="en" aria-pressed="false">EN</button>
          <button class="lang-switch__button" type="button" data-lang="ru" aria-pressed="false">RU</button>
        </div>
      </div>
    </header>

    <main class="settings">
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
              <span class="setting-title" data-i18n="chrome.testProfile"></span>
              <span class="setting-meta" data-i18n="chrome.testProfileMeta"></span>
            </div>
            <button class="button" id="test-profile" type="button">
              <span class="button__label" id="test-label" data-i18n="chrome.testProfileAction"></span>
            </button>
          </div>
        </div>
      </section>

      <section class="glass group group--icon">
        <div class="group-header">
          <h2 data-i18n="icon.title"></h2>
        </div>

        <div class="dock-preview" role="img" data-i18n-aria="icon.dockPreview">
          <div class="dock-slot">
            <img id="dock-finder" alt="Finder" draggable="false" />
            <span>Finder</span>
          </div>
          <div class="dock-slot">
            <img id="dock-safari" alt="Safari" draggable="false" />
            <span>Safari</span>
          </div>
          <div class="dock-slot dock-slot--chrome">
            <img id="dock-chrome" alt="Chrome" draggable="false" />
            <span>Chrome</span>
          </div>
        </div>

        <div
          class="icon-drop"
          id="icon-drop"
          role="button"
          tabindex="0"
          data-i18n-aria="icon.choose"
        >
          <img class="icon-drop__image" id="icon-preview" alt="" draggable="false" hidden />
          <div class="icon-drop__empty" id="icon-drop-empty">
            <span class="icon-drop__title" data-i18n="icon.dropTitle"></span>
            <span class="icon-drop__hint" data-i18n="icon.dropHint"></span>
          </div>
        </div>

        <div class="icon-toolbar">
          <button class="button" id="choose-icon" type="button">
            <span data-i18n="icon.choose"></span>
          </button>
          <button class="button" id="preset-icon" type="button">
            <span data-i18n="icon.preset"></span>
          </button>
        </div>

        <div class="icon-footer">
          <span class="icon-meta" id="icon-meta"></span>
          <div class="icon-footer__actions">
            <button class="button" id="restore-icon" type="button" disabled>
              <span id="restore-label" data-i18n="icon.restore"></span>
            </button>
            <button class="button button--primary" id="apply-icon" type="button" disabled>
              <span class="button__label" id="apply-label" data-i18n="icon.apply"></span>
            </button>
          </div>
        </div>

        <input
          id="icon-input"
          type="file"
          accept=".png,.jpg,.jpeg,.webp,.icns,image/png,image/jpeg,image/webp"
          hidden
        />
      </section>

      <section class="glass group">
        <div class="group-header">
          <h2 data-i18n="tweaks.interfaceTitle"></h2>
        </div>
        <div class="group-body">
          ${tweakRows(INTERFACE_TWEAKS)}
        </div>
      </section>

      <section class="glass group">
        <div class="group-header">
          <h2 data-i18n="tweaks.privacyTitle"></h2>
        </div>
        <div class="group-body">
          ${tweakRows(PRIVACY_TWEAKS)}
        </div>
        <div class="group-footer">
          <span class="group-note" data-i18n="tweaks.restartHint"></span>
        </div>
      </section>

      <section class="glass group">
        <div class="group-header">
          <h2 data-i18n="cache.title"></h2>
          <button class="icon-button" id="refresh-cache" type="button" aria-label="Refresh cache">
            ${icon("refresh", 15)}
          </button>
        </div>
        <div class="group-meta">
          <span id="cache-profiles"></span>
        </div>
        <div class="group-body">
          ${CACHE_ROWS.map(
            (row) => `
          <div class="setting-row cache-row">
            <label class="cache-select">
              <input class="cache-check" type="checkbox" data-cache-id="${row.id}" checked />
              <span class="setting-row__text">
                <span class="setting-title" data-i18n="${row.title}"></span>
                <span class="setting-meta" data-i18n="${row.meta}"></span>
              </span>
            </label>
            <span class="cache-size" id="cache-size-${row.id}">—</span>
          </div>`,
          ).join("")}
        </div>
        <div class="group-footer group-footer--split">
          <span class="group-note" id="cache-hint" data-i18n="cache.hint"></span>
          <button class="button button--primary" id="clean-cache" type="button">
            <span id="clean-label" data-i18n="cache.clean"></span>
          </button>
        </div>
      </section>

      <section class="glass group">
        <div class="group-header">
          <h2 data-i18n="reset.title"></h2>
        </div>
        <div class="group-body">
          <div class="setting-row">
            <div class="setting-row__text">
              <span class="setting-title" data-i18n="reset.row"></span>
              <span class="setting-meta" data-i18n="reset.meta"></span>
            </div>
            <button class="button button--danger" id="reset-all" type="button">
              <span id="reset-label" data-i18n="reset.action"></span>
            </button>
          </div>
        </div>
      </section>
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
  renderIconState();
  renderTweaks();
  renderCache();
}

function renderStatus(): void {
  const header = document.querySelector<HTMLElement>("#header-status");
  const headerText = document.querySelector<HTMLElement>("#header-status-text");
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
    const restartText = t(running || checking ? "chrome.restart" : "chrome.open");
    restartButton.title = restartText;
    restartButton.setAttribute("aria-label", restartText);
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

function renderIconState(): void {
  const preview = document.querySelector<HTMLImageElement>("#icon-preview");
  const empty = document.querySelector<HTMLElement>("#icon-drop-empty");
  const dockChrome = document.querySelector<HTMLImageElement>("#dock-chrome");
  const applyButton = document.querySelector<HTMLButtonElement>("#apply-icon");
  const restoreButton = document.querySelector<HTMLButtonElement>("#restore-icon");
  const chooseButton = document.querySelector<HTMLButtonElement>("#choose-icon");
  const presetButton = document.querySelector<HTMLButtonElement>("#preset-icon");
  const meta = document.querySelector<HTMLElement>("#icon-meta");
  const applyLabel = document.querySelector<HTMLElement>("#apply-label");
  const restoreLabel = document.querySelector<HTMLElement>("#restore-label");

  const current = pendingPreview?.dataUrl ?? iconStatus?.currentIcon ?? null;
  const selected = pendingPreview?.dataUrl ?? (iconStatus?.customActive ? iconStatus?.currentIcon ?? null : null);

  if (preview) {
    if (selected) {
      preview.src = selected;
      preview.hidden = false;
    } else {
      preview.removeAttribute("src");
      preview.hidden = true;
    }
  }
  if (empty) empty.hidden = selected !== null;

  if (dockChrome) {
    if (current) {
      dockChrome.src = current;
      dockChrome.hidden = false;
    } else {
      dockChrome.removeAttribute("src");
      dockChrome.hidden = true;
    }
  }

  if (applyButton) {
    applyButton.disabled =
      iconBusy !== null || pendingPreview === null || !(iconStatus?.chromeFound ?? true);
  }
  if (restoreButton) {
    restoreButton.disabled = iconBusy !== null || !(iconStatus?.canRestore ?? false);
  }
  if (chooseButton) chooseButton.disabled = iconBusy === "apply" || iconBusy === "restore";
  if (presetButton) presetButton.disabled = iconBusy === "apply" || iconBusy === "restore";

  if (applyLabel) {
    applyLabel.textContent = iconBusy === "apply" ? t("icon.applying") : t("icon.apply");
  }
  if (restoreLabel) {
    restoreLabel.textContent = iconBusy === "restore" ? t("icon.restoring") : t("icon.restore");
  }

  if (!meta) return;
  if (iconBusy === "preview") {
    meta.textContent = t("icon.ready");
  } else if (!iconStatus) {
    meta.textContent = t("icon.ready");
  } else if (!iconStatus.chromeFound) {
    meta.textContent = t("icon.noChrome");
  } else if (pendingPreview) {
    meta.textContent = interpolate(t("icon.selected"), { name: pendingPreview.fileName });
  } else if (iconStatus.customActive) {
    meta.textContent = t("icon.customActive");
  } else {
    meta.textContent = t("icon.nativeActive");
  }
}

function renderTweaks(): void {
  const enabled = new Map((policies?.tweaks ?? []).map((tweak) => [tweak.id, tweak.enabled]));
  for (const toggle of document.querySelectorAll<HTMLButtonElement>("[data-tweak]")) {
    const id = toggle.dataset.tweak ?? "";
    const on = enabled.get(id) ?? false;
    toggle.classList.toggle("is-on", on);
    toggle.setAttribute("aria-checked", String(on));
    toggle.disabled = policyBusy !== null;
    toggle.classList.toggle("is-busy", policyBusy === id);
  }
}

function renderCache(): void {
  const sizes = new Map((cacheStatus?.categories ?? []).map((item) => [item.id, item.bytes]));

  const profiles = document.querySelector<HTMLElement>("#cache-profiles");
  if (profiles) {
    profiles.textContent = cacheStatus
      ? interpolate(t("cache.profiles"), { count: String(cacheStatus.profileCount) })
      : "";
  }

  for (const row of CACHE_ROWS) {
    const size = document.querySelector<HTMLElement>(`#cache-size-${row.id}`);
    if (size) size.textContent = cacheStatus ? formatBytes(sizes.get(row.id) ?? 0) : "—";
    const check = document.querySelector<HTMLInputElement>(`[data-cache-id="${row.id}"]`);
    if (check) {
      check.checked = selectedCache.has(row.id);
      check.disabled = cacheBusy;
    }
  }

  const running = cacheStatus?.running ?? false;
  const hint = document.querySelector<HTMLElement>("#cache-hint");
  if (hint) {
    hint.textContent = running ? t("cache.running") : t("cache.hint");
    hint.classList.toggle("is-warning", running);
  }

  const cleanButton = document.querySelector<HTMLButtonElement>("#clean-cache");
  if (cleanButton) {
    cleanButton.disabled = cacheBusy || running || selectedCache.size === 0 || !cacheStatus;
    cleanButton.classList.toggle("is-busy", cacheBusy);
  }
  const cleanLabel = document.querySelector<HTMLElement>("#clean-label");
  if (cleanLabel) cleanLabel.textContent = cacheBusy ? t("cache.cleaning") : t("cache.clean");

  const resetButton = document.querySelector<HTMLButtonElement>("#reset-all");
  if (resetButton) {
    resetButton.disabled = resetBusy;
    resetButton.classList.toggle("is-busy", resetBusy);
  }
  const resetLabel = document.querySelector<HTMLElement>("#reset-label");
  if (resetLabel) resetLabel.textContent = resetBusy ? t("reset.resetting") : t("reset.action");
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

async function loadIconState(): Promise<void> {
  try {
    const [status, dock] = await Promise.all([getIconStatus(), getDockIcons()]);
    iconStatus = status;

    const finder = document.querySelector<HTMLImageElement>("#dock-finder");
    const safari = document.querySelector<HTMLImageElement>("#dock-safari");
    if (finder && dock.finder) finder.src = dock.finder;
    if (safari && dock.safari) safari.src = dock.safari;

    renderIconState();
  } catch (error) {
    showToast(interpolate(t("icon.error"), { error: errorMessage(error) }), "error");
    renderIconState();
  }
}

async function loadPolicies(): Promise<void> {
  try {
    policies = await getPolicies();
  } catch (error) {
    showToast(interpolate(t("tweaks.error"), { error: errorMessage(error) }), "error");
  }
  renderTweaks();
}

async function loadCache(manual = false): Promise<void> {
  try {
    cacheStatus = await getCacheStatus();
    renderCache();
    if (manual) showToast(t("toast.statusUpdated"), "success");
  } catch (error) {
    showToast(interpolate(t("cache.error"), { error: errorMessage(error) }), "error");
    renderCache();
  }
}

async function toggleTweak(id: string, enabled: boolean): Promise<void> {
  if (policyBusy !== null) return;
  policyBusy = id;
  renderTweaks();
  try {
    policies = await setPolicy(id, enabled);
    showToast(t("tweaks.updated"), "success");
  } catch (error) {
    showToast(interpolate(t("tweaks.error"), { error: errorMessage(error) }), "error");
  } finally {
    policyBusy = null;
    renderTweaks();
  }
}

function selectedCacheBytes(): number {
  const sizes = new Map((cacheStatus?.categories ?? []).map((item) => [item.id, item.bytes]));
  let total = 0;
  for (const id of selectedCache) total += sizes.get(id) ?? 0;
  return total;
}

async function handleCleanCache(): Promise<void> {
  if (cacheBusy) return;
  if (selectedCache.size === 0) {
    showToast(t("cache.nothing"), "info");
    return;
  }
  const before = selectedCacheBytes();
  cacheBusy = true;
  renderCache();
  try {
    cacheStatus = await cleanCache([...selectedCache]);
    showToast(
      interpolate(t("cache.done"), {
        size: formatBytes(Math.max(0, before - selectedCacheBytes())),
      }),
      "success",
    );
  } catch (error) {
    showToast(interpolate(t("cache.error"), { error: errorMessage(error) }), "error");
  } finally {
    cacheBusy = false;
    renderCache();
  }
}

async function handleResetAll(): Promise<void> {
  if (resetBusy) return;
  resetBusy = true;
  renderCache();
  try {
    const outcome = await resetAll();
    policies = outcome.policies;
    iconStatus = await getIconStatus();
    renderTweaks();
    renderIconState();
    showToast(t("reset.done"), "success");
  } catch (error) {
    showToast(interpolate(t("reset.error"), { error: errorMessage(error) }), "error");
  } finally {
    resetBusy = false;
    renderCache();
  }
}

function bytesToBase64(bytes: Uint8Array): string {
  const chunk = 0x8000;
  let binary = "";
  for (let index = 0; index < bytes.length; index += chunk) {
    binary += String.fromCharCode(...bytes.subarray(index, index + chunk));
  }
  return btoa(binary);
}

function iconExtension(name: string): string {
  return name.split(".").pop()?.toLowerCase() ?? "";
}

async function previewFile(file: File): Promise<void> {
  if (iconBusy) return;
  const extension = iconExtension(file.name);
  if (!ICON_EXTENSIONS.has(extension)) {
    showToast(t("icon.error").replace("{error}", "PNG, JPG, WebP or ICNS"), "error");
    return;
  }
  if (file.size > MAX_ICON_BYTES) {
    showToast(t("icon.error").replace("{error}", "30 MB"), "error");
    return;
  }

  iconBusy = "preview";
  renderIconState();
  try {
    const bytes = new Uint8Array(await file.arrayBuffer());
    pendingPreview = await previewIcon(file.name, bytesToBase64(bytes));
  } catch (error) {
    showToast(interpolate(t("icon.error"), { error: errorMessage(error) }), "error");
  } finally {
    iconBusy = null;
    renderIconState();
  }
}

async function handlePreset(): Promise<void> {
  if (iconBusy) return;
  iconBusy = "preview";
  renderIconState();
  try {
    pendingPreview = await previewPresetIcon();
  } catch (error) {
    showToast(interpolate(t("icon.error"), { error: errorMessage(error) }), "error");
  } finally {
    iconBusy = null;
    renderIconState();
  }
}

async function handleApplyIcon(): Promise<void> {
  if (iconBusy || !pendingPreview) return;
  iconBusy = "apply";
  renderIconState();
  try {
    iconStatus = await applyIcon();
    pendingPreview = null;
    showToast(t("icon.applied"), "success");
  } catch (error) {
    showToast(interpolate(t("icon.error"), { error: errorMessage(error) }), "error");
  } finally {
    iconBusy = null;
    renderIconState();
  }
}

async function handleRestoreIcon(): Promise<void> {
  if (iconBusy) return;
  iconBusy = "restore";
  renderIconState();
  try {
    iconStatus = await restoreIcon();
    pendingPreview = null;
    showToast(t("icon.restored"), "success");
  } catch (error) {
    showToast(interpolate(t("icon.error"), { error: errorMessage(error) }), "error");
  } finally {
    iconBusy = null;
    renderIconState();
  }
}

function openIconPicker(): void {
  document.querySelector<HTMLInputElement>("#icon-input")?.click();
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

  document.querySelector<HTMLButtonElement>("#choose-icon")?.addEventListener("click", openIconPicker);
  document.querySelector<HTMLButtonElement>("#preset-icon")?.addEventListener("click", () => {
    void handlePreset();
  });
  document.querySelector<HTMLButtonElement>("#apply-icon")?.addEventListener("click", () => {
    void handleApplyIcon();
  });
  document.querySelector<HTMLButtonElement>("#restore-icon")?.addEventListener("click", () => {
    void handleRestoreIcon();
  });

  for (const toggle of document.querySelectorAll<HTMLButtonElement>("[data-tweak]")) {
    toggle.addEventListener("click", () => {
      const id = toggle.dataset.tweak;
      if (!id) return;
      const next = toggle.getAttribute("aria-checked") !== "true";
      void toggleTweak(id, next);
    });
  }

  for (const check of document.querySelectorAll<HTMLInputElement>("[data-cache-id]")) {
    check.addEventListener("change", () => {
      const id = check.dataset.cacheId;
      if (!id) return;
      if (check.checked) selectedCache.add(id);
      else selectedCache.delete(id);
      renderCache();
    });
  }

  document.querySelector<HTMLButtonElement>("#refresh-cache")?.addEventListener("click", () => {
    void loadCache(true);
  });
  document.querySelector<HTMLButtonElement>("#clean-cache")?.addEventListener("click", () => {
    void handleCleanCache();
  });
  document.querySelector<HTMLButtonElement>("#reset-all")?.addEventListener("click", () => {
    void handleResetAll();
  });

  const drop = document.querySelector<HTMLElement>("#icon-drop");
  drop?.addEventListener("click", openIconPicker);
  drop?.addEventListener("keydown", (event) => {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      openIconPicker();
    }
  });

  const input = document.querySelector<HTMLInputElement>("#icon-input");
  input?.addEventListener("change", () => {
    const file = input.files?.[0];
    if (file) void previewFile(file);
    input.value = "";
  });

  if (drop) {
    const stop = (event: DragEvent) => {
      event.preventDefault();
      event.stopPropagation();
    };
    drop.addEventListener("dragenter", (event) => {
      stop(event);
      drop.classList.add("is-dragging");
    });
    drop.addEventListener("dragover", (event) => {
      stop(event);
      drop.classList.add("is-dragging");
    });
    drop.addEventListener("dragleave", (event) => {
      stop(event);
      drop.classList.remove("is-dragging");
    });
    drop.addEventListener("drop", (event) => {
      stop(event);
      drop.classList.remove("is-dragging");
      const file = event.dataTransfer?.files?.[0];
      if (file) void previewFile(file);
    });
  }

  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "visible") {
      void refreshChrome();
      void loadCache();
    }
  });
}

async function boot(): Promise<void> {
  const stored = readStoredLanguage();
  systemLocale = await getSystemLocale();
  language = stored ?? resolveLanguage(systemLocale);

  appRoot!.innerHTML = template();
  bindEvents();
  applyLanguage();
  document.documentElement.classList.add("is-ready");

  await Promise.all([refreshChrome(), loadIconState(), loadPolicies(), loadCache()]);
  statusTimer = window.setInterval(() => {
    if (document.visibilityState === "visible") {
      void refreshChrome();
      void loadCache();
    }
  }, POLL_INTERVAL_MS);

  window.addEventListener("beforeunload", () => {
    if (statusTimer) window.clearInterval(statusTimer);
  });
}

void boot();
