import {
  addBang,
  applyBangs,
  applyIcon,
  cleanCache,
  deleteCustomBang,
  editBang,
  exportBangs,
  getBangs,
  getBackupStatus,
  getCacheStatus,
  getChromeStatus,
  getDockIcons,
  getGoogleAgents,
  getIconStatus,
  getPermissions,
  getPolicies,
  getProfiles,
  getResourceMode,
  getSyncAgent,
  iconFallback,
  getSystemLocale,
  importBangs,
  launchEphemeralWindow,
  previewIcon,
  resetAll,
  resetBangs,
  resetPermissions,
  restoreFromBackup,
  restoreMissingBangs,
  restartChrome,
  restoreIcon,
  revokePermission,
  setGoogleAgents,
  setPolicy,
  setResourceMode,
  setSyncAgent,
  type BangState,
  type BangsStatus,
  type BackupStatus,
  type CacheStatus,
  type ChromeStatus,
  type GoogleAgentsStatus,
  type IconPreview,
  type IconStatus,
  type PermissionsStatus,
  type PolicyStatus,
  type ProfileInfo,
  type ResourceMode,
} from "./lib/api.js";
import { validateBangDraft } from "./lib/bang-edit.js";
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
interface BangEditDraft {
  id: string;
  keyword: string;
  name: string;
  url: string;
}
type ToastTone = "info" | "success" | "error";

interface TweakMeta {
  id: string;
  title: TranslationKey;
  meta: TranslationKey;
  tip: TranslationKey;
}

const INTERFACE_TWEAKS: TweakMeta[] = [
  { id: "lens", title: "tweaks.lens", meta: "tweaks.lensMeta", tip: "tweaks.lensTip" },
  {
    id: "promotions",
    title: "tweaks.promotions",
    meta: "tweaks.promotionsMeta",
    tip: "tweaks.promotionsTip",
  },
];

const PRIVACY_TWEAKS: TweakMeta[] = [
  {
    id: "backgroundMode",
    title: "tweaks.backgroundMode",
    meta: "tweaks.backgroundModeMeta",
    tip: "tweaks.backgroundModeTip",
  },
  {
    id: "metrics",
    title: "tweaks.metrics",
    meta: "tweaks.metricsMeta",
    tip: "tweaks.metricsTip",
  },
  {
    id: "httpsOnly",
    title: "tweaks.httpsOnly",
    meta: "tweaks.httpsOnlyMeta",
    tip: "tweaks.httpsOnlyTip",
  },
  {
    id: "webrtcLeak",
    title: "tweaks.webrtcLeak",
    meta: "tweaks.webrtcLeakMeta",
    tip: "tweaks.webrtcLeakTip",
  },
  {
    id: "blockNotifications",
    title: "tweaks.blockNotifications",
    meta: "tweaks.blockNotificationsMeta",
    tip: "tweaks.blockNotificationsTip",
  },
  {
    id: "blockGeolocation",
    title: "tweaks.blockGeolocation",
    meta: "tweaks.blockGeolocationMeta",
    tip: "tweaks.blockGeolocationTip",
  },
  {
    id: "syncPreferences",
    title: "tweaks.syncPreferences",
    meta: "tweaks.syncPreferencesMeta",
    tip: "tweaks.syncPreferencesTip",
  },
];

const AI_TWEAKS: TweakMeta[] = [
  { id: "aiMode", title: "ai.mode", meta: "ai.modeMeta", tip: "ai.modeTip" },
  { id: "gemini", title: "ai.gemini", meta: "ai.geminiMeta", tip: "ai.geminiTip" },
  { id: "localModel", title: "ai.localModel", meta: "ai.localModelMeta", tip: "ai.localModelTip" },
  {
    id: "helpMeWrite",
    title: "ai.helpMeWrite",
    meta: "ai.helpMeWriteMeta",
    tip: "ai.helpMeWriteTip",
  },
  {
    id: "historySearch",
    title: "ai.historySearch",
    meta: "ai.historySearchMeta",
    tip: "ai.historySearchTip",
  },
  { id: "tabCompare", title: "ai.tabCompare", meta: "ai.tabCompareMeta", tip: "ai.tabCompareTip" },
  {
    id: "createThemes",
    title: "ai.createThemes",
    meta: "ai.createThemesMeta",
    tip: "ai.createThemesTip",
  },
  { id: "devtoolsAi", title: "ai.devtoolsAi", meta: "ai.devtoolsAiMeta", tip: "ai.devtoolsAiTip" },
];

const CACHE_ROWS: { id: string; title: TranslationKey; meta: TranslationKey; tip: TranslationKey }[] =
  [
    { id: "cache", title: "cache.cache", meta: "cache.cacheMeta", tip: "cache.cacheTip" },
    {
      id: "serviceWorker",
      title: "cache.serviceWorker",
      meta: "cache.serviceWorkerMeta",
      tip: "cache.serviceWorkerTip",
    },
  ];

const RESOURCE_MODES: { id: ResourceMode; label: TranslationKey; meta: TranslationKey }[] = [
  { id: "off", label: "resources.off", meta: "resources.offMeta" },
  { id: "auto", label: "resources.auto", meta: "resources.autoMeta" },
  { id: "eco", label: "resources.eco", meta: "resources.ecoMeta" },
  { id: "max", label: "resources.max", meta: "resources.maxMeta" },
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
let bangs: BangsStatus | null = null;
let profiles: ProfileInfo[] = [];
let selectedProfileDir: string | null = null;
let profileBusy = false;
let resourceMode: ResourceMode = "off";
let resourceBusy = false;
let googleAgents: GoogleAgentsStatus | null = null;
let agentsBusy = false;
let permissionsStatus: PermissionsStatus | null = null;
let permissionBusy = false;
let backupStatus: BackupStatus | null = null;
let backupBusy = false;
let bangsError: string | null = null;
let editingBangId: string | null = null;
let bangEditDraft: BangEditDraft | null = null;
let bangEditError: string | null = null;
let bangEditFormEl: HTMLElement | null = null;
let policyBusy: string | null = null;
let cacheBusy = false;
let bangsBusy = false;
let restoreBusy = false;
let syncAgentBusy = false;
let syncAgentEnabled = false;
let resetBusy = false;
let selectedCache = new Set<string>(["cache", "serviceWorker"]);
let iconFallbackVisible = false;
let selectedBangs = new Set<string>();
let bangFilter = "";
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

/** True for text-entry controls: their native keyboard navigation must never be intercepted. */
function isTextEntryElement(element: Element | null): boolean {
  if (!(element instanceof HTMLElement)) return false;
  if (element.isContentEditable) return true;
  if (element.tagName === "TEXTAREA") return true;
  if (element.tagName !== "INPUT") return false;
  const type = (element as HTMLInputElement).type;
  return !["button", "checkbox", "file", "hidden", "image", "radio", "range", "reset", "submit"].includes(
    type,
  );
}

function isChromeRunningError(message: string): boolean {
  return (
    message.includes("Close Google Chrome first") ||
    message.includes("Chrome is running")
  );
}

function showBangsError(error: unknown, fallbackKey: TranslationKey): void {
  const message = errorMessage(error);
  if (isChromeRunningError(message)) {
    showToast(t("bangs.chromeRunning"), "info");
    return;
  }
  showToast(interpolate(t(fallbackKey), { error: message }), "error");
}

function timeLabel(date: Date): string {
  return date.toLocaleTimeString(language === "ru" ? "ru-RU" : "en-US", {
    hour: "2-digit",
    minute: "2-digit",
  });
}

function hint(tip: TranslationKey): string {
  return `<span class="hint" tabindex="0" role="note"><span class="hint__mark" aria-hidden="true">?</span><span class="hint__tip" data-i18n="${tip}"></span></span>`;
}

function profileDir(): string | undefined {
  return selectedProfileDir ?? undefined;
}

function profileSelect(id: string, className = "profile-select"): string {
  return `<select class="${className}" id="${id}" data-profile-select data-i18n-aria="profiles.title"></select>`;
}

function tweakRow(item: TweakMeta): string {
  return `
          <div class="setting-row">
            <div class="setting-row__text">
              <span class="setting-title-line">
                <span class="setting-title" data-i18n="${item.title}"></span>
                ${hint(item.tip)}
              </span>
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
    <div class="app-scroll" id="app-scroll">
    <header class="titlebar" data-tauri-drag-region="deep">
      <div class="titlebar__identity">
        <img class="app-icon" src="/public/chromify-icon.png" alt="" draggable="false" />
        <span class="app-name">Chromify</span>
        <span class="titlebar__separator" aria-hidden="true"></span>
        <div class="chrome-indicator" id="header-status" data-state="checking" aria-live="polite" data-tauri-drag-region="false">
          <span class="chrome-indicator__dot" aria-hidden="true"></span>
          <span id="header-status-text" data-i18n="titlebar.checking"></span>
        </div>
      </div>

      <div class="titlebar__controls">
        <div class="header-profile" id="header-profile" hidden>
          ${profileSelect("header-profile-select", "profile-select profile-select--header")}
        </div>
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
              <span class="setting-title-line">
                <span class="setting-title" data-i18n="chrome.ephemeralWindow"></span>
                ${hint("chrome.ephemeralWindowTip")}
              </span>
              <span class="setting-meta" data-i18n="chrome.ephemeralWindowMeta"></span>
            </div>
            <button class="button" id="test-profile" type="button">
              <span class="button__label" id="test-label" data-i18n="chrome.openAction"></span>
            </button>
          </div>
        </div>
      </section>

      <section class="glass group group--resources">
        <div class="group-header">
          <h2 class="group-title-line">
            <span data-i18n="resources.title"></span>
            ${hint("resources.tip")}
          </h2>
          <span class="resource-active" id="resource-active"></span>
        </div>
        <div class="resource-body">
          <div class="segmented" id="resource-segmented" role="group" data-i18n-aria="resources.title">
            ${RESOURCE_MODES.map(
              (mode) => `
            <button
              class="segmented__item"
              type="button"
              data-resource-mode="${mode.id}"
              aria-pressed="false"
            ><span data-i18n="${mode.label}"></span></button>`,
            ).join("")}
          </div>
          <span class="resource-meta" id="resource-meta"></span>
        </div>
        <div class="group-footer">
          <span class="group-note" data-i18n="resources.note"></span>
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

        <button class="button icon-fallback" id="icon-fallback" type="button" hidden>
          <span data-i18n="icon.fallback"></span>
        </button>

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
          <div class="setting-row">
            <div class="setting-row__text">
              <span class="setting-title-line">
                <span class="setting-title" data-i18n="agents.title"></span>
                ${hint("agents.tip")}
              </span>
              <span class="setting-meta" id="agents-meta"></span>
            </div>
            <button
              class="switch"
              id="google-agents-toggle"
              type="button"
              role="switch"
              aria-checked="false"
              data-i18n-aria="agents.title"
            >
              <span class="switch__knob" aria-hidden="true"></span>
            </button>
          </div>
        </div>
      </section>

      <section class="glass group group--ai">
        <div class="group-header">
          <h2 class="group-title-line">
            <span data-i18n="ai.title"></span>
            ${hint("ai.note")}
          </h2>
        </div>
        <div class="group-body">
          ${tweakRows(AI_TWEAKS)}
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
          ${profileSelect("cache-profile", "profile-select profile-select--inline")}
          <span class="separator" aria-hidden="true">·</span>
          <span id="cache-profiles"></span>
        </div>
        <div class="group-body">
          ${CACHE_ROWS.map(
            (row) => `
          <div class="setting-row cache-row">
            <label class="cache-select">
              <input class="cache-check" type="checkbox" data-cache-id="${row.id}" checked />
              <span class="setting-row__text">
                <span class="setting-title-line">
                  <span class="setting-title" data-i18n="${row.title}"></span>
                  ${hint(row.tip)}
                </span>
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

      <section class="glass group group--bangs">
        <div class="group-header">
          <h2 class="group-title-line">
            <span data-i18n="bangs.title"></span>
            ${hint("bangs.tip")}
          </h2>
          <span class="group-count" id="bangs-count"></span>
        </div>

        <div class="group-meta">
          ${profileSelect("bangs-profile-select", "profile-select profile-select--inline")}
          <span class="separator" aria-hidden="true">·</span>
          <span id="bangs-profile"></span>
        </div>

        <div class="restore-banner" id="restore-banner" hidden>
          <div class="restore-banner__text">
            <span class="restore-banner__title" id="restore-banner-text"></span>
            <span class="restore-banner__hint" id="restore-banner-hint"></span>
          </div>
          <button class="button button--primary" id="restore-missing" type="button">
            <span id="restore-missing-label" data-i18n="bangs.restoreAction"></span>
          </button>
        </div>

        <div class="bangs-toolbar">
          <input
            class="text-input"
            id="bangs-filter"
            type="search"
            autocomplete="off"
            spellcheck="false"
            data-i18n-placeholder="bangs.filter"
          />
          <div class="button-row">
            <button class="button" id="bangs-export" type="button">
              <span data-i18n="bangs.export"></span>
            </button>
            <button class="button" id="bangs-import" type="button">
              <span data-i18n="bangs.import"></span>
            </button>
          </div>
        </div>
        <input id="bangs-import-input" type="file" accept="application/json,.json" hidden />

        <div class="bangs-list" id="bangs-list" role="group" data-i18n-aria="bangs.title"></div>

        <div class="bangs-custom">
          <span class="bangs-custom__title" data-i18n="bangs.customTitle"></span>
          <div class="bangs-custom__grid">
            <input
              class="text-input"
              id="bang-short"
              type="text"
              autocomplete="off"
              spellcheck="false"
              data-i18n-placeholder="bangs.shortPlaceholder"
              data-i18n-aria="bangs.short"
            />
            <input
              class="text-input"
              id="bang-name"
              type="text"
              autocomplete="off"
              spellcheck="false"
              data-i18n-placeholder="bangs.name"
              data-i18n-aria="bangs.name"
            />
            <input
              class="text-input bangs-custom__url"
              id="bang-url"
              type="text"
              autocomplete="off"
              spellcheck="false"
              data-i18n-placeholder="bangs.urlPlaceholder"
              data-i18n-aria="bangs.url"
            />
            <button class="button bangs-custom__add" id="bang-add" type="button">
              <span data-i18n="bangs.add"></span>
            </button>
          </div>
        </div>

        <div class="group-footer group-footer--split">
          <span class="group-note" id="bangs-note" data-i18n="bangs.ready"></span>
          <div class="button-row">
            <button class="button" id="bangs-reset" type="button">
              <span data-i18n="bangs.reset"></span>
            </button>
            <button class="button button--primary" id="bangs-apply" type="button">
              <span id="bangs-apply-label" data-i18n="bangs.apply"></span>
            </button>
          </div>
        </div>

        <div class="setting-row bangs-agent-row">
          <div class="setting-row__text">
            <span class="setting-title-line">
              <span class="setting-title" data-i18n="bangs.agent"></span>
              ${hint("bangs.agentTip")}
            </span>
            <span class="setting-meta" data-i18n="bangs.agentMeta"></span>
          </div>
          <button
            class="switch"
            id="sync-agent-toggle"
            type="button"
            role="switch"
            aria-checked="false"
            data-i18n-aria="bangs.agent"
          >
            <span class="switch__knob" aria-hidden="true"></span>
          </button>
        </div>
      </section>

      <section class="glass group group--permissions">
        <div class="group-header">
          <h2 class="group-title-line">
            <span data-i18n="permissions.title"></span>
            ${hint("permissions.tip")}
          </h2>
          <span class="group-count" id="permissions-count"></span>
        </div>
        <div class="group-meta">
          ${profileSelect("permissions-profile-select", "profile-select profile-select--inline")}
          <span class="separator" aria-hidden="true">·</span>
          <span id="permissions-profile"></span>
        </div>
        <div class="permission-list" id="permission-list" role="group" data-i18n-aria="permissions.title"></div>
        <div class="group-footer group-footer--split">
          <span class="group-note" id="permissions-note"></span>
          <button class="button" id="permissions-reset" type="button">
            <span id="permissions-reset-label" data-i18n="permissions.reset"></span>
          </button>
        </div>
      </section>

      <section class="glass group group--backup">
        <div class="group-header">
          <h2 class="group-title-line">
            <span data-i18n="backup.title"></span>
            ${hint("backup.tip")}
          </h2>
        </div>
        <div class="group-body">
          <div class="setting-row">
            <div class="setting-row__text">
              <span class="setting-title" data-i18n="backup.row"></span>
              <span class="setting-meta" data-i18n="backup.meta"></span>
            </div>
            <button class="button" id="restore-backup" type="button" disabled>
              <span id="restore-backup-label" data-i18n="backup.action"></span>
            </button>
          </div>
        </div>
        <div class="group-footer">
          <span class="group-note" id="backup-note"></span>
        </div>
      </section>

      <section class="glass group">
        <div class="group-header">
          <h2 data-i18n="reset.title"></h2>
        </div>
        <div class="group-body">
          <div class="setting-row">
            <div class="setting-row__text">
              <span class="setting-title-line">
                <span class="setting-title" data-i18n="reset.row"></span>
                ${hint("reset.tip")}
              </span>
              <span class="setting-meta" data-i18n="reset.meta"></span>
            </div>
            <button class="button button--danger" id="reset-all" type="button">
              <span id="reset-label" data-i18n="reset.action"></span>
            </button>
          </div>
        </div>
        <div class="group-footer">
          <span class="group-note" data-i18n="reset.managedNote"></span>
        </div>
      </section>
    </main>
    </div>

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
  for (const element of document.querySelectorAll<HTMLInputElement>("[data-i18n-placeholder]")) {
    const key = element.dataset.i18nPlaceholder as TranslationKey | undefined;
    if (key) element.placeholder = t(key);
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
  renderProfiles();
  renderResources();
  renderAgents();
  renderCache();
  renderBangs();
  renderPermissions();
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
      busy === "test" ? t("chrome.launchingEphemeral") : t("chrome.openAction");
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
  const fallbackButton = document.querySelector<HTMLButtonElement>("#icon-fallback");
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
  if (fallbackButton) {
    fallbackButton.hidden = !iconFallbackVisible || iconBusy !== null;
    fallbackButton.disabled = iconBusy !== null;
  }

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

function renderProfiles(): void {
  const selects = document.querySelectorAll<HTMLSelectElement>("[data-profile-select]");
  const multiple = profiles.length > 1;
  for (const select of selects) {
    select.textContent = "";
    if (profiles.length === 0) {
      const option = document.createElement("option");
      option.value = "";
      option.textContent = t("common.notAvailable");
      select.append(option);
    } else {
      for (const profile of profiles) {
        const option = document.createElement("option");
        option.value = profile.dir;
        option.textContent = profile.active
          ? `${profile.name} · ${t("profiles.active")}`
          : profile.name;
        select.append(option);
      }
    }
    select.value = selectedProfileDir ?? profiles.find((profile) => profile.active)?.dir ?? "";
    select.disabled = profileBusy || !multiple;
    select.title = t("profiles.tip");
    select.hidden = !multiple;
    const separator = select.nextElementSibling as HTMLElement | null;
    if (separator?.classList.contains("separator")) separator.hidden = !multiple;
  }

  const header = document.querySelector<HTMLElement>("#header-profile");
  if (header) header.hidden = !multiple;
}

function renderResources(): void {
  const active = RESOURCE_MODES.find((mode) => mode.id === resourceMode) ?? RESOURCE_MODES[0];
  const meta = document.querySelector<HTMLElement>("#resource-meta");
  if (meta) meta.textContent = t(active.meta);

  const indicator = document.querySelector<HTMLElement>("#resource-active");
  if (indicator) {
    indicator.textContent = resourceBusy
      ? t("resources.applying")
      : interpolate(t("resources.active"), { mode: t(active.label) });
  }

  for (const button of document.querySelectorAll<HTMLButtonElement>("[data-resource-mode]")) {
    const mode = button.dataset.resourceMode;
    const selected = mode === resourceMode;
    button.classList.toggle("is-active", selected);
    button.setAttribute("aria-pressed", String(selected));
    button.disabled = resourceBusy || !mode;
  }
}

function renderAgents(): void {
  const toggle = document.querySelector<HTMLButtonElement>("#google-agents-toggle");
  const meta = document.querySelector<HTMLElement>("#agents-meta");
  const total = googleAgents?.agents.length ?? 0;
  const activeCount = googleAgents?.activeCount ?? 0;

  if (toggle) {
    const on = activeCount > 0;
    toggle.classList.toggle("is-on", on);
    toggle.setAttribute("aria-checked", String(on));
    toggle.disabled = agentsBusy || total === 0;
    toggle.classList.toggle("is-busy", agentsBusy);
  }

  if (meta) {
    if (total === 0) {
      meta.textContent = t("agents.none");
    } else {
      meta.textContent = `${interpolate(t("agents.active"), {
        count: String(activeCount),
      })} · ${interpolate(t("agents.disabled"), {
        count: String(googleAgents?.disabledCount ?? 0),
      })}`;
    }
  }
}

function renderCache(): void {
  const sizes = new Map((cacheStatus?.categories ?? []).map((item) => [item.id, item.bytes]));

  const profiles = document.querySelector<HTMLElement>("#cache-profiles");
  if (profiles) {
    if (!cacheStatus) {
      profiles.textContent = "";
    } else {
      const parts = [
        interpolate(t("cache.profiles"), { count: String(cacheStatus.profileCount) }),
      ];
      if (cacheStatus.profileName) {
        parts.push(interpolate(t("cache.activeProfile"), { name: cacheStatus.profileName }));
      }
      profiles.textContent = parts.join(" · ");
    }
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

function validateBangDraftMessage(draft: BangEditDraft): string | null {
  const issue = validateBangDraft(draft, bangs?.bangs ?? []);
  if (!issue) return null;
  if (issue.code === "shortInvalid") return t("bangs.shortInvalid");
  if (issue.code === "nameInvalid") return t("bangs.nameInvalid");
  if (issue.code === "urlInvalid") return t("bangs.urlInvalid");
  return interpolate(t("bangs.editDuplicate"), { keyword: issue.keyword, name: issue.name });
}

function createBangEditForm(bang: BangState): HTMLElement {
  const form = document.createElement("div");
  form.className = "bang-edit-form";
  form.id = "bang-edit-form";
  form.dataset.bangId = bang.id;

  const source: BangEditDraft =
    bangEditDraft && bangEditDraft.id === bang.id
      ? bangEditDraft
      : { id: bang.id, keyword: bang.keyword, name: bang.name, url: bang.url };

  const fields: {
    field: keyof Pick<BangEditDraft, "keyword" | "name" | "url">;
    value: string;
    placeholder: TranslationKey;
    aria: TranslationKey;
    wide?: boolean;
  }[] = [
    {
      field: "keyword",
      value: source.keyword,
      placeholder: "bangs.shortPlaceholder",
      aria: "bangs.short",
    },
    { field: "name", value: source.name, placeholder: "bangs.name", aria: "bangs.name" },
    {
      field: "url",
      value: source.url,
      placeholder: "bangs.urlPlaceholder",
      aria: "bangs.url",
      wide: true,
    },
  ];
  for (const item of fields) {
    const input = document.createElement("input");
    input.className = `text-input${item.wide ? " bang-edit-form__wide" : ""}`;
    input.type = "text";
    input.autocomplete = "off";
    input.spellcheck = false;
    input.value = item.value;
    input.placeholder = t(item.placeholder);
    input.setAttribute("aria-label", t(item.aria));
    input.dataset.field = item.field;
    form.append(input);
  }

  const error = document.createElement("div");
  error.className = "bang-edit-form__error";
  error.setAttribute("role", "alert");
  error.hidden = true;
  form.append(error);

  const actions = document.createElement("div");
  actions.className = "bang-edit-form__actions";
  const cancel = document.createElement("button");
  cancel.className = "button";
  cancel.type = "button";
  cancel.dataset.bangCancel = bang.id;
  cancel.textContent = t("bangs.cancel");
  const save = document.createElement("button");
  save.className = "button button--primary";
  save.type = "button";
  save.dataset.bangSave = bang.id;
  save.textContent = t("bangs.save");
  actions.append(cancel, save);
  form.append(actions);
  return form;
}

// Sync labels, disabled states and inline validation without touching the input nodes
// themselves, so the caret and focus survive background refreshes.
function syncBangEditForm(): void {
  const form = bangEditFormEl;
  if (!form) return;
  const draft = bangEditDraft;
  for (const input of form.querySelectorAll<HTMLInputElement>("input[data-field]")) {
    input.disabled = bangsBusy;
    const field = input.dataset.field;
    if (field === "keyword") {
      input.placeholder = t("bangs.shortPlaceholder");
      input.setAttribute("aria-label", t("bangs.short"));
    } else if (field === "name") {
      input.placeholder = t("bangs.name");
      input.setAttribute("aria-label", t("bangs.name"));
    } else if (field === "url") {
      input.placeholder = t("bangs.urlPlaceholder");
      input.setAttribute("aria-label", t("bangs.url"));
    }
  }
  const cancel = form.querySelector<HTMLButtonElement>("button[data-bang-cancel]");
  if (cancel) {
    cancel.textContent = t("bangs.cancel");
    cancel.disabled = bangsBusy;
  }
  const save = form.querySelector<HTMLButtonElement>("button[data-bang-save]");
  const validation = draft ? validateBangDraftMessage(draft) : t("bangs.shortInvalid");
  if (save) {
    save.textContent = t("bangs.save");
    save.disabled = bangsBusy || validation !== null;
  }
  const error = form.querySelector<HTMLElement>(".bang-edit-form__error");
  const message = bangEditError ?? validation;
  if (error) {
    error.hidden = !message;
    error.textContent = message ?? "";
  }
  form.classList.toggle("has-error", message !== null);
}

function beginBangEdit(id: string): void {
  if (editingBangId === id) return;
  endBangEdit();
  const bang = bangs?.bangs.find((item) => item.id === id);
  if (!bang) return;
  editingBangId = id;
  bangEditDraft = { id: bang.id, keyword: bang.keyword, name: bang.name, url: bang.url };
  bangEditError = null;
  renderBangs();
  const input = bangEditFormEl?.querySelector<HTMLInputElement>('input[data-field="keyword"]');
  if (input && !input.disabled) {
    input.focus();
    input.select();
  }
}

function endBangEdit(): void {
  editingBangId = null;
  bangEditDraft = null;
  bangEditError = null;
  bangEditFormEl = null;
}

function renderBangs(): void {
  const list = document.querySelector<HTMLElement>("#bangs-list");
  const count = document.querySelector<HTMLElement>("#bangs-count");
  if (!list) return;

  if (editingBangId && bangs && !bangs.bangs.some((bang) => bang.id === editingBangId)) {
    endBangEdit();
  }
  const query = bangFilter.trim().toLowerCase();
  const all = bangs?.bangs ?? [];
  const visible = all.filter(
    (bang) =>
      bang.id === editingBangId ||
      !query ||
      bang.name.toLowerCase().includes(query) ||
      bang.keyword.toLowerCase().includes(query),
  );

  // The edit form is never removed or moved while it is showing: only the rows
  // around it are rebuilt, so typing keeps focus, caret position and characters.
  const activeForm =
    bangEditFormEl && bangEditFormEl.dataset.bangId === editingBangId ? bangEditFormEl : null;
  const editingBang = editingBangId ? all.find((bang) => bang.id === editingBangId) : undefined;
  const form = activeForm ?? (editingBang ? createBangEditForm(editingBang) : null);
  if (form) bangEditFormEl = form;
  const attachedForm = form && list.contains(form) ? form : null;

  const before = document.createDocumentFragment();
  const after = document.createDocumentFragment();
  let placed = !form;

  const appendRow = (bang: BangState): void => {
    const row = document.createElement("div");
    row.className = "bang-row";

    const toggle = document.createElement("label");
    toggle.className = "bang-toggle";
    const check = document.createElement("input");
    check.type = "checkbox";
    check.className = "bang-check";
    check.checked = selectedBangs.has(bang.id);
    check.disabled = bangsBusy;
    check.dataset.bangId = bang.id;
    const key = document.createElement("code");
    key.className = "bang-key";
    key.textContent = bang.keyword;
    const name = document.createElement("span");
    name.className = "bang-name";
    name.textContent = bang.name;
    toggle.append(check, key, name);
    if (!bang.builtin) {
      const tag = document.createElement("span");
      tag.className = "bang-tag";
      tag.textContent = "+";
      toggle.append(tag);
    }

    const actions = document.createElement("div");
    actions.className = "bang-actions";
    const edit = document.createElement("button");
    edit.className = "bang-action";
    edit.type = "button";
    edit.dataset.bangEdit = bang.id;
    edit.textContent = t("bangs.edit");
    edit.disabled = bangsBusy;
    actions.append(edit);
    if (!bang.builtin) {
      const remove = document.createElement("button");
      remove.className = "bang-action bang-action--danger";
      remove.type = "button";
      remove.dataset.bangDelete = bang.id;
      remove.textContent = t("bangs.delete");
      remove.disabled = bangsBusy;
      actions.append(remove);
    }

    row.append(toggle, actions);
    (placed ? after : before).append(row);
  };

  const appendEmpty = (text: string): void => {
    const empty = document.createElement("p");
    empty.className = "bang-empty";
    empty.textContent = text;
    (placed ? after : before).append(empty);
  };

  if (bangsError) {
    appendEmpty(
      isChromeRunningError(bangsError) ? t("bangs.chromeRunning") : t("bangs.unavailable"),
    );
  }
  if (!bangsError && visible.length === 0) {
    appendEmpty(t("bangs.empty"));
  } else {
    for (const bang of visible) {
      if (bang.id === editingBangId && form) {
        placed = true;
        continue;
      }
      appendRow(bang);
    }
  }

  if (attachedForm) {
    // Remove only stale siblings; the attached form node itself stays in place.
    for (const child of [...list.children]) {
      if (child !== attachedForm) child.remove();
    }
    list.insertBefore(before, attachedForm);
    list.append(after);
  } else if (form) {
    list.replaceChildren(before, form, after);
  } else {
    list.replaceChildren(before, after);
  }
  if (form) syncBangEditForm();

  if (count) {
    count.textContent = bangsError
      ? ""
      : interpolate(t("bangs.count"), { count: String(selectedBangs.size) });
  }

  const missing = bangsError ? 0 : bangs?.missingCount ?? 0;
  const banner = document.querySelector<HTMLElement>("#restore-banner");
  if (banner) {
    banner.hidden = missing === 0;
    if (missing > 0) {
      const text = document.querySelector<HTMLElement>("#restore-banner-text");
      const hint = document.querySelector<HTMLElement>("#restore-banner-hint");
      if (text) text.textContent = interpolate(t("bangs.missing"), { count: String(missing) });
      if (hint) hint.textContent = (bangs?.missingKeywords ?? []).join(" · ");
    }
  }
  const restoreButton = document.querySelector<HTMLButtonElement>("#restore-missing");
  if (restoreButton) {
    restoreButton.disabled = restoreBusy || bangsBusy;
    restoreButton.classList.toggle("is-busy", restoreBusy);
  }
  const restoreLabel = document.querySelector<HTMLElement>("#restore-missing-label");
  if (restoreLabel) {
    restoreLabel.textContent = restoreBusy ? t("bangs.restoring") : t("bangs.restoreAction");
  }

  const agentToggle = document.querySelector<HTMLButtonElement>("#sync-agent-toggle");
  if (agentToggle) {
    agentToggle.classList.toggle("is-on", syncAgentEnabled);
    agentToggle.setAttribute("aria-checked", String(syncAgentEnabled));
    agentToggle.disabled = syncAgentBusy;
    agentToggle.classList.toggle("is-busy", syncAgentBusy);
  }

  const profile = document.querySelector<HTMLElement>("#bangs-profile");
  if (profile) {
    profile.textContent =
      bangs?.profileName
        ? interpolate(t("bangs.activeProfile"), { name: bangs.profileName })
        : "";
  }

  const running = bangs?.chromeRunning ?? false;
  const note = document.querySelector<HTMLElement>("#bangs-note");
  if (note) {
    note.textContent = bangsError
      ? isChromeRunningError(bangsError)
        ? t("bangs.chromeRunning")
        : interpolate(t("bangs.readError"), { error: bangsError })
      : running
        ? t("bangs.running")
        : t("bangs.ready");
    note.classList.toggle("is-warning", running || bangsError !== null);
  }

  const apply = document.querySelector<HTMLButtonElement>("#bangs-apply");
  if (apply) {
    apply.disabled = bangsBusy || running || !bangs;
    apply.classList.toggle("is-busy", bangsBusy);
  }
  const applyLabel = document.querySelector<HTMLElement>("#bangs-apply-label");
  if (applyLabel) applyLabel.textContent = bangsBusy ? t("bangs.applying") : t("bangs.apply");
  const reset = document.querySelector<HTMLButtonElement>("#bangs-reset");
  if (reset) reset.disabled = bangsBusy || running;
  const add = document.querySelector<HTMLButtonElement>("#bang-add");
  if (add) add.disabled = bangsBusy;
  for (const tool of ["#bangs-export", "#bangs-import"]) {
    const button = document.querySelector<HTMLButtonElement>(tool);
    if (button) button.disabled = bangsBusy || !bangs;
  }
}

function renderPermissions(): void {
  const list = document.querySelector<HTMLElement>("#permission-list");
  const count = document.querySelector<HTMLElement>("#permissions-count");
  const profile = document.querySelector<HTMLElement>("#permissions-profile");
  const note = document.querySelector<HTMLElement>("#permissions-note");
  const reset = document.querySelector<HTMLButtonElement>("#permissions-reset");
  const resetLabel = document.querySelector<HTMLElement>("#permissions-reset-label");
  if (!list) return;

  const entries = permissionsStatus?.permissions ?? [];
  list.textContent = "";

  if (entries.length === 0) {
    const empty = document.createElement("p");
    empty.className = "permission-empty";
    empty.textContent = t("permissions.empty");
    list.append(empty);
  } else {
    const groups = new Map<string, typeof entries>();
    for (const entry of entries) {
      const existing = groups.get(entry.domain) ?? [];
      existing.push(entry);
      groups.set(entry.domain, existing);
    }
    for (const [domain, items] of groups) {
      const row = document.createElement("div");
      row.className = "permission-row";
      const name = document.createElement("span");
      name.className = "permission-domain";
      name.textContent = domain;
      const tags = document.createElement("div");
      tags.className = "permission-tags";
      for (const item of items) {
        const tag = document.createElement("button");
        tag.className = "permission-tag";
        tag.type = "button";
        tag.dataset.permission = item.permission;
        tag.dataset.pattern = item.pattern;
        tag.title = t("permissions.revoke");
        tag.disabled = permissionBusy || (permissionsStatus?.chromeRunning ?? false);
        const label = document.createElement("span");
        label.textContent = t(`permissions.${item.permission}` as TranslationKey);
        const cross = document.createElement("span");
        cross.className = "permission-tag__remove";
        cross.setAttribute("aria-hidden", "true");
        cross.textContent = "×";
        tag.append(label, cross);
        tags.append(tag);
      }
      row.append(name, tags);
      list.append(row);
    }
  }

  if (count) {
    count.textContent = entries.length > 0 ? String(entries.length) : "";
  }
  if (profile) {
    profile.textContent = permissionsStatus?.profileName
      ? interpolate(t("bangs.activeProfile"), { name: permissionsStatus.profileName })
      : "";
  }

  const running = permissionsStatus?.chromeRunning ?? false;
  if (note) {
    note.textContent = running ? t("permissions.running") : t("permissions.backup");
    note.classList.toggle("is-warning", running);
  }
  if (reset) {
    reset.disabled =
      permissionBusy || running || entries.length === 0 || !permissionsStatus;
    reset.classList.toggle("is-busy", permissionBusy);
  }
  if (resetLabel) {
    resetLabel.textContent = permissionBusy ? t("permissions.resetting") : t("permissions.reset");
  }
}

function renderBackup(): void {
  const note = document.querySelector<HTMLElement>("#backup-note");
  const button = document.querySelector<HTMLButtonElement>("#restore-backup");
  const label = document.querySelector<HTMLElement>("#restore-backup-label");
  const preferences = backupStatus?.preferencesAvailable ?? false;
  const webData = backupStatus?.webDataAvailable ?? false;
  const available = preferences || webData;
  const running = backupStatus?.chromeRunning ?? false;

  if (note) {
    if (!backupStatus) {
      note.textContent = "";
    } else if (running) {
      note.textContent = t("backup.running");
    } else if (!available) {
      note.textContent = t("backup.none");
    } else {
      note.textContent = interpolate(t("backup.available"), { name: backupStatus.profileName });
    }
    note.classList.toggle("is-warning", running || !available);
  }
  if (button) {
    button.disabled = backupBusy || !available || running;
    button.classList.toggle("is-busy", backupBusy);
  }
  if (label) {
    label.textContent = backupBusy ? t("backup.restoring") : t("backup.action");
  }
}

async function loadBackup(): Promise<void> {
  try {
    backupStatus = await getBackupStatus(profileDir());
  } catch {
    backupStatus = null;
  }
  renderBackup();
}

async function handleRestoreBackup(): Promise<void> {
  if (backupBusy) return;
  backupBusy = true;
  renderBackup();
  try {
    await restoreFromBackup(profileDir());
    showToast(t("backup.restored"), "success");
    await Promise.all([loadBangs(true), loadPermissions(), loadBackup()]);
    await refreshChrome();
  } catch (error) {
    const message = errorMessage(error);
    if (isChromeRunningError(message)) {
      showToast(t("backup.chromeRunning"), "info");
    } else {
      showToast(interpolate(t("backup.error"), { error: message }), "error");
    }
    await loadBackup();
  } finally {
    backupBusy = false;
    renderBackup();
  }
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
    cacheStatus = await getCacheStatus(profileDir());
    renderCache();
    if (manual) showToast(t("toast.statusUpdated"), "success");
  } catch (error) {
    showToast(interpolate(t("cache.error"), { error: errorMessage(error) }), "error");
    renderCache();
  }
}

async function loadProfiles(): Promise<void> {
  try {
    profiles = await getProfiles();
    if (!selectedProfileDir) {
      selectedProfileDir =
        profiles.find((profile) => profile.active)?.dir ?? profiles[0]?.dir ?? null;
    }
  } catch {
    profiles = [];
  }
  renderProfiles();
}

async function loadResources(): Promise<void> {
  try {
    resourceMode = (await getResourceMode()).mode;
  } catch {
    resourceMode = "off";
  }
  renderResources();
}

async function loadAgents(): Promise<void> {
  try {
    googleAgents = await getGoogleAgents();
  } catch {
    googleAgents = null;
  }
  renderAgents();
}

async function loadPermissions(): Promise<void> {
  try {
    permissionsStatus = await getPermissions(profileDir());
  } catch (error) {
    showToast(interpolate(t("permissions.error"), { error: errorMessage(error) }), "error");
  }
  renderPermissions();
}

async function loadSyncAgent(): Promise<void> {
  try {
    syncAgentEnabled = await getSyncAgent();
  } catch {
    syncAgentEnabled = false;
  }
  renderBangs();
}

async function loadBangs(syncSelection = false): Promise<void> {
  try {
    const first = bangs === null;
    bangs = await getBangs(profileDir());
    bangsError = null;
    if (syncSelection || first) {
      selectedBangs = new Set(bangs.bangs.filter((bang) => bang.selected).map((bang) => bang.id));
    }
  } catch (error) {
    // Never show a failed read as “0 keywords”: surface the real error.
    bangs = null;
    bangsError = errorMessage(error);
    if (!isChromeRunningError(bangsError)) {
      showToast(interpolate(t("bangs.error"), { error: bangsError }), "error");
    }
  }
  renderBangs();
}

async function handleApplyBangs(): Promise<void> {
  if (bangsBusy) return;
  bangsBusy = true;
  renderBangs();
  try {
    bangs = await applyBangs([...selectedBangs], profileDir());
    showToast(t("bangs.applied"), "success");
  } catch (error) {
    showBangsError(error, "bangs.error");
  } finally {
    bangsBusy = false;
    renderBangs();
  }
}

async function handleResetBangs(): Promise<void> {
  if (bangsBusy) return;
  bangsBusy = true;
  renderBangs();
  try {
    bangs = await resetBangs(profileDir());
    selectedBangs.clear();
    showToast(t("bangs.removed"), "success");
  } catch (error) {
    showBangsError(error, "bangs.error");
  } finally {
    bangsBusy = false;
    renderBangs();
  }
}

async function handleRestoreMissing(): Promise<void> {
  if (restoreBusy || bangsBusy) return;
  restoreBusy = true;
  renderBangs();
  try {
    const restored = bangs?.missingCount ?? 0;
    bangs = await restoreMissingBangs(profileDir());
    selectedBangs = new Set(bangs.bangs.filter((bang) => bang.selected).map((bang) => bang.id));
    showToast(interpolate(t("bangs.restored"), { count: String(restored) }), "success");
    await refreshChrome();
  } catch (error) {
    showBangsError(error, "bangs.restoreError");
  } finally {
    restoreBusy = false;
    renderBangs();
  }
}

async function handleToggleSyncAgent(): Promise<void> {
  if (syncAgentBusy) return;
  syncAgentBusy = true;
  const next = !syncAgentEnabled;
  renderBangs();
  try {
    syncAgentEnabled = await setSyncAgent(next);
    showToast(t(next ? "bangs.agentOn" : "bangs.agentOff"), "success");
  } catch (error) {
    showToast(interpolate(t("bangs.agentError"), { error: errorMessage(error) }), "error");
  } finally {
    syncAgentBusy = false;
    renderBangs();
  }
}

async function handleAddBang(): Promise<void> {
  if (bangsBusy) return;
  const short = document.querySelector<HTMLInputElement>("#bang-short");
  const name = document.querySelector<HTMLInputElement>("#bang-name");
  const url = document.querySelector<HTMLInputElement>("#bang-url");
  if (!short || !name || !url) return;

  const before = new Set((bangs?.bangs ?? []).map((bang) => bang.id));
  bangsBusy = true;
  renderBangs();
  try {
    bangs = await addBang(short.value, name.value, url.value, profileDir());
    for (const bang of bangs.bangs) {
      if (!before.has(bang.id)) selectedBangs.add(bang.id);
    }
    short.value = "";
    name.value = "";
    url.value = "";
    showToast(t("bangs.added"), "success");
  } catch (error) {
    showBangsError(error, "bangs.addError");
  } finally {
    bangsBusy = false;
    renderBangs();
  }
}

async function handleSetResourceMode(mode: ResourceMode): Promise<void> {
  if (resourceBusy || mode === resourceMode) return;
  resourceBusy = true;
  renderResources();
  try {
    resourceMode = (await setResourceMode(mode)).mode;
    showToast(t("resources.applied"), "success");
  } catch (error) {
    showToast(interpolate(t("resources.error"), { error: errorMessage(error) }), "error");
  } finally {
    resourceBusy = false;
    renderResources();
  }
}

async function handleToggleAgents(): Promise<void> {
  if (agentsBusy || !googleAgents || googleAgents.agents.length === 0) return;
  const next = googleAgents.activeCount === 0;
  agentsBusy = true;
  renderAgents();
  try {
    googleAgents = await setGoogleAgents(next);
    showToast(t("agents.updated"), "success");
  } catch (error) {
    showToast(interpolate(t("agents.error"), { error: errorMessage(error) }), "error");
  } finally {
    agentsBusy = false;
    renderAgents();
  }
}

async function handleRevokePermission(permission: string, pattern: string): Promise<void> {
  if (permissionBusy) return;
  permissionBusy = true;
  renderPermissions();
  try {
    permissionsStatus = await revokePermission(permission, pattern, profileDir());
    showToast(t("permissions.revoked"), "success");
  } catch (error) {
    showToast(interpolate(t("permissions.error"), { error: errorMessage(error) }), "error");
  } finally {
    permissionBusy = false;
    renderPermissions();
  }
}

async function handleResetPermissions(): Promise<void> {
  if (permissionBusy) return;
  permissionBusy = true;
  renderPermissions();
  try {
    permissionsStatus = await resetPermissions(profileDir());
    showToast(t("permissions.resetDone"), "success");
  } catch (error) {
    showToast(interpolate(t("permissions.error"), { error: errorMessage(error) }), "error");
  } finally {
    permissionBusy = false;
    renderPermissions();
  }
}

async function handleExportBangs(): Promise<void> {
  if (bangsBusy) return;
  bangsBusy = true;
  renderBangs();
  try {
    const json = await exportBangs(profileDir());
    const blob = new Blob([json], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url;
    link.download = "chromify-bangs.json";
    link.click();
    window.setTimeout(() => URL.revokeObjectURL(url), 1_000);
    showToast(t("bangs.exported"), "success");
  } catch (error) {
    showBangsError(error, "bangs.exportError");
  } finally {
    bangsBusy = false;
    renderBangs();
  }
}

async function handleImportBangs(file: File): Promise<void> {
  if (bangsBusy) return;
  bangsBusy = true;
  renderBangs();
  try {
    bangs = await importBangs(await file.text(), profileDir());
    selectedBangs = new Set(bangs.bangs.filter((bang) => bang.selected).map((bang) => bang.id));
    showToast(t("bangs.imported"), "success");
  } catch (error) {
    showBangsError(error, "bangs.importError");
  } finally {
    bangsBusy = false;
    renderBangs();
  }
}

function readBangEditDraft(id: string, form: HTMLElement | null): BangEditDraft | null {
  const short = form?.querySelector<HTMLInputElement>('[data-field="keyword"]');
  const name = form?.querySelector<HTMLInputElement>('[data-field="name"]');
  const url = form?.querySelector<HTMLInputElement>('[data-field="url"]');
  if (!short || !name || !url) return bangEditDraft;
  return { id, keyword: short.value, name: name.value, url: url.value };
}

async function handleSaveBang(id: string): Promise<void> {
  if (bangsBusy || editingBangId !== id) return;
  const draft = readBangEditDraft(id, bangEditFormEl) ?? bangEditDraft;
  if (!draft) return;
  bangEditDraft = draft;

  const validation = validateBangDraftMessage(draft);
  if (validation) {
    bangEditError = null;
    syncBangEditForm();
    return;
  }

  bangsBusy = true;
  bangEditError = null;
  renderBangs();
  let failed = false;
  try {
    bangs = await editBang(id, draft.keyword, draft.name, draft.url, profileDir());
    endBangEdit();
    showToast(t("bangs.edited"), "success");
  } catch (error) {
    failed = true;
    if (editingBangId === id) {
      const message = errorMessage(error);
      bangEditError = isChromeRunningError(message)
        ? t("bangs.chromeRunning")
        : interpolate(t("bangs.editError"), { error: message });
    }
    showBangsError(error, "bangs.editError");
  } finally {
    bangsBusy = false;
    renderBangs();
    if (failed && editingBangId === id) {
      bangEditFormEl?.querySelector<HTMLInputElement>('input[data-field="keyword"]')?.focus();
    }
  }
}

async function handleDeleteBang(id: string): Promise<void> {
  if (bangsBusy) return;
  bangsBusy = true;
  renderBangs();
  try {
    bangs = await deleteCustomBang(id, profileDir());
    selectedBangs.delete(id);
    if (editingBangId === id) editingBangId = null;
    showToast(t("bangs.deleted"), "success");
  } catch (error) {
    showBangsError(error, "bangs.deleteError");
  } finally {
    bangsBusy = false;
    renderBangs();
  }
}

async function selectProfile(dir: string): Promise<void> {
  if (!dir || dir === selectedProfileDir || profileBusy) return;
  selectedProfileDir = dir;
  endBangEdit();
  profileBusy = true;
  renderProfiles();
  try {
    await Promise.all([loadCache(), loadBangs(true), loadPermissions(), loadBackup()]);
  } finally {
    profileBusy = false;
    renderProfiles();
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
    cacheStatus = await cleanCache([...selectedCache], profileDir());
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
    if (outcome.bangsCleared) selectedBangs.clear();
    if (outcome.agentRemoved) syncAgentEnabled = false;
    resourceMode = "off";
    editingBangId = null;
    renderTweaks();
    renderIconState();
    renderResources();
    await Promise.all([loadBangs(outcome.bangsCleared), loadAgents(), loadPermissions()]);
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
    iconFallbackVisible = false;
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
    iconFallbackVisible = false;
    showToast(t("icon.applied"), "success");
  } catch (error) {
    iconFallbackVisible = true;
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
    iconFallbackVisible = false;
    showToast(t("icon.restored"), "success");
  } catch (error) {
    showToast(interpolate(t("icon.error"), { error: errorMessage(error) }), "error");
  } finally {
    iconBusy = null;
    renderIconState();
  }
}

async function handleIconFallback(): Promise<void> {
  if (iconBusy) return;
  try {
    const result = await iconFallback();
    showToast(interpolate(t("icon.fallbackDone"), { path: result.path }), "success");
  } catch (error) {
    showToast(interpolate(t("icon.error"), { error: errorMessage(error) }), "error");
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
    await launchEphemeralWindow();
    showToast(t("toast.ephemeralOpened"), "success");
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
  document.querySelector<HTMLButtonElement>("#apply-icon")?.addEventListener("click", () => {
    void handleApplyIcon();
  });
  document.querySelector<HTMLButtonElement>("#restore-icon")?.addEventListener("click", () => {
    void handleRestoreIcon();
  });
  document.querySelector<HTMLButtonElement>("#icon-fallback")?.addEventListener("click", () => {
    void handleIconFallback();
  });

  for (const toggle of document.querySelectorAll<HTMLButtonElement>("[data-tweak]")) {
    toggle.addEventListener("click", () => {
      const id = toggle.dataset.tweak;
      if (!id) return;
      const next = toggle.getAttribute("aria-checked") !== "true";
      void toggleTweak(id, next);
    });
  }

  for (const button of document.querySelectorAll<HTMLButtonElement>("[data-resource-mode]")) {
    button.addEventListener("click", () => {
      const mode = button.dataset.resourceMode as ResourceMode | undefined;
      if (mode === "off" || mode === "auto" || mode === "eco" || mode === "max") {
        void handleSetResourceMode(mode);
      }
    });
  }

  document
    .querySelector<HTMLButtonElement>("#google-agents-toggle")
    ?.addEventListener("click", () => {
      void handleToggleAgents();
    });

  for (const select of document.querySelectorAll<HTMLSelectElement>("[data-profile-select]")) {
    select.addEventListener("change", () => {
      void selectProfile(select.value);
    });
  }

  document.querySelector<HTMLButtonElement>("#restore-backup")?.addEventListener("click", () => {
    void handleRestoreBackup();
  });
  document.querySelector<HTMLButtonElement>("#permissions-reset")?.addEventListener("click", () => {
    void handleResetPermissions();
  });
  document.querySelector<HTMLElement>("#permission-list")?.addEventListener("click", (event) => {
    const target = (event.target as HTMLElement).closest<HTMLElement>("[data-permission]");
    if (!target) return;
    const permission = target.dataset.permission;
    const pattern = target.dataset.pattern;
    if (permission && pattern) void handleRevokePermission(permission, pattern);
  });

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

  document.querySelector<HTMLButtonElement>("#bangs-apply")?.addEventListener("click", () => {
    void handleApplyBangs();
  });
  document.querySelector<HTMLButtonElement>("#bangs-reset")?.addEventListener("click", () => {
    void handleResetBangs();
  });
  document.querySelector<HTMLButtonElement>("#restore-missing")?.addEventListener("click", () => {
    void handleRestoreMissing();
  });
  document.querySelector<HTMLButtonElement>("#sync-agent-toggle")?.addEventListener("click", () => {
    void handleToggleSyncAgent();
  });
  document.querySelector<HTMLButtonElement>("#bang-add")?.addEventListener("click", () => {
    void handleAddBang();
  });
  document.querySelector<HTMLButtonElement>("#bangs-export")?.addEventListener("click", () => {
    void handleExportBangs();
  });
  document.querySelector<HTMLButtonElement>("#bangs-import")?.addEventListener("click", () => {
    document.querySelector<HTMLInputElement>("#bangs-import-input")?.click();
  });
  document.querySelector<HTMLInputElement>("#bangs-import-input")?.addEventListener("change", (event) => {
    const input = event.target as HTMLInputElement;
    const file = input.files?.[0];
    if (file) void handleImportBangs(file);
    input.value = "";
  });
  document.querySelector<HTMLInputElement>("#bangs-filter")?.addEventListener("input", (event) => {
    bangFilter = (event.target as HTMLInputElement).value;
    renderBangs();
  });
  document.querySelector<HTMLElement>("#bangs-list")?.addEventListener("change", (event) => {
    const check = event.target as HTMLInputElement;
    if (!check.classList.contains("bang-check")) return;
    const id = check.dataset.bangId;
    if (!id) return;
    if (check.checked) selectedBangs.add(id);
    else selectedBangs.delete(id);
    renderBangs();
  });
  document.querySelector<HTMLElement>("#bangs-list")?.addEventListener("click", (event) => {
    const target = (event.target as HTMLElement).closest<HTMLElement>("button");
    if (!target) return;
    const editId = target.dataset.bangEdit;
    const saveId = target.dataset.bangSave;
    const cancelId = target.dataset.bangCancel;
    const deleteId = target.dataset.bangDelete;
    if (editId) {
      beginBangEdit(editId);
    } else if (saveId) {
      void handleSaveBang(saveId);
    } else if (cancelId) {
      endBangEdit();
      renderBangs();
      document
        .querySelector<HTMLButtonElement>(`#bangs-list button[data-bang-edit="${CSS.escape(cancelId)}"]`)
        ?.focus();
    } else if (deleteId) {
      void handleDeleteBang(deleteId);
    }
  });
  document.querySelector<HTMLElement>("#bangs-list")?.addEventListener("input", (event) => {
    const form = bangEditFormEl;
    const target = event.target as HTMLInputElement | null;
    if (!form || !target || !form.contains(target)) return;
    const field = target.dataset.field;
    if (field !== "keyword" && field !== "name" && field !== "url") return;
    if (!bangEditDraft) return;
    bangEditDraft = { ...bangEditDraft, [field]: target.value };
    bangEditError = null;
    syncBangEditForm();
  });
  document.querySelector<HTMLElement>("#bangs-list")?.addEventListener("keydown", (event) => {
    const form = bangEditFormEl;
    const target = event.target as HTMLElement | null;
    if (!form || !target || !form.contains(target)) return;
    if (event.isComposing || event.keyCode === 229) return;
    // Caret navigation belongs to the text field: never intercept arrows (or any
    // other shortcut) while the user is editing text.
    if (isTextEntryElement(target) || isTextEntryElement(document.activeElement)) {
      const input =
        target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement
          ? target
          : document.activeElement instanceof HTMLInputElement ||
              document.activeElement instanceof HTMLTextAreaElement
            ? document.activeElement
            : null;
      // macOS WebKit scrolls the page on plain Home/End instead of moving the caret
      // inside a text field, so move the caret explicitly and keep the viewport still.
      if (input && (event.key === "Home" || event.key === "End") && !event.metaKey && !event.altKey && !event.ctrlKey) {
        event.preventDefault();
        const end = event.key === "End";
        const length = input.value.length;
        if (event.shiftKey) {
          const anchor = input.selectionDirection === "backward" ? input.selectionEnd : input.selectionStart;
          if (end) input.setSelectionRange(anchor, length, "forward");
          else input.setSelectionRange(anchor, 0, "backward");
        } else {
          const position = end ? length : 0;
          input.setSelectionRange(position, position);
        }
        return;
      }
      if (event.key !== "Enter" && event.key !== "Escape") return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      if (editingBangId) void handleSaveBang(editingBangId);
    } else if (event.key === "Escape") {
      event.preventDefault();
      const id = editingBangId;
      endBangEdit();
      renderBangs();
      if (id) {
        document.querySelector<HTMLButtonElement>(`button[data-bang-edit="${CSS.escape(id)}"]`)?.focus();
      }
    }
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
      if (editingBangId === null) void loadBangs();
      void loadPermissions();
      void loadBackup();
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

  await loadProfiles();
  await Promise.all([
    refreshChrome(),
    loadIconState(),
    loadPolicies(),
    loadResources(),
    loadAgents(),
    loadCache(),
    loadBangs(),
    loadPermissions(),
    loadBackup(),
    loadSyncAgent(),
  ]);
  statusTimer = window.setInterval(() => {
    if (document.visibilityState === "visible") {
      void refreshChrome();
      void loadCache();
      // Never replace the bang snapshot under an open editor: a refresh while
      // Chrome is running would wipe the list and the draft with it.
      if (editingBangId === null) void loadBangs();
    }
  }, POLL_INTERVAL_MS);

  window.addEventListener("beforeunload", () => {
    if (statusTimer) window.clearInterval(statusTimer);
  });
}

void boot();
