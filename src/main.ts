import {
  getChromeStatus,
  getSystemLocale,
  launchTestProfile,
  quitChromify,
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

type BusyAction = "restart" | "test" | null;
type ToastTone = "info" | "success" | "error";

const LANGUAGE_KEY = "chromify.language";
const POLL_INTERVAL_MS = 5_000;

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
  restart:
    '<path d="M3 12a9 9 0 1 0 3.2-6.9"/><path d="M3 4v5h5"/><path d="M12 8v4l2.5 1.5"/>',
  flask:
    '<path d="M9 3h6"/><path d="M10 3v5.2a2 2 0 0 1-.3 1L5.4 17a2 2 0 0 0 1.7 3h9.8a2 2 0 0 0 1.7-3l-4.3-7.8a2 2 0 0 1-.3-1V3"/><path d="M7.5 15h9"/>',
  globe:
    '<circle cx="12" cy="12" r="9"/><path d="M3 12h18"/><path d="M12 3a14.5 14.5 0 0 1 0 18a14.5 14.5 0 0 1 0-18Z"/>',
  spark:
    '<path d="m12 3 1.6 4.4L18 9l-4.4 1.6L12 15l-1.6-4.4L6 9l4.4-1.6L12 3Z"/><path d="m19 14 .8 2.2L22 17l-2.2.8L19 20l-.8-2.2L16 17l2.2-.8L19 14Z"/><path d="m5 14 .6 1.7 1.7.6-1.7.6L5 18.6l-.6-1.7-1.7-.6 1.7-.6L5 14Z"/>',
  sliders:
    '<path d="M4 7h10"/><path d="M18 7h2"/><circle cx="16" cy="7" r="2"/><path d="M4 17h2"/><path d="M10 17h10"/><circle cx="8" cy="17" r="2"/>',
  broom:
    '<path d="m14 4 4 4"/><path d="M9.5 8.5 15.5 2.5l6 6-6 6"/><path d="M12 7 3 16l5 5 9-9"/><path d="m5 18 2 2"/>',
  tab:
    '<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M3 9h18"/><path d="M7 6.5h.01"/>',
  power:
    '<path d="M12 3v9"/><path d="M6.3 6.3a8 8 0 1 0 11.4 0"/>',
  check: '<path d="m5 12 4 4L19 6"/>',
  shield:
    '<path d="M12 3 5 6v5c0 4.4 2.8 7.7 7 9 4.2-1.3 7-4.6 7-9V6l-7-3Z"/><path d="m9.5 11.5 1.8 1.8 3.6-3.6"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5"/><path d="M12 8h.01"/>',
} as const;

function icon(name: keyof typeof iconPaths, size = 18): string {
  return `<svg class="icon" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${iconPaths[name]}</svg>`;
}

const t = (key: TranslationKey): string => translate(language, key);

function readStoredLanguage(): Language | null {
  try {
    const stored = localStorage.getItem(LANGUAGE_KEY);
    return languageFromTag(stored);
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
    <div class="ambient ambient--one" aria-hidden="true"></div>
    <div class="ambient ambient--two" aria-hidden="true"></div>
    <div class="grain" aria-hidden="true"></div>

    <header class="titlebar" data-tauri-drag-region>
      <div class="brand" data-tauri-drag-region>
        <div class="brand-mark" aria-hidden="true">
          <span class="brand-mark__ring"></span>
          <span class="brand-mark__letter">C</span>
        </div>
        <div class="brand-copy" data-tauri-drag-region>
          <span class="brand-name">Chromify</span>
          <span class="brand-badge"><span class="brand-badge__dot"></span><span data-i18n="app.badge"></span></span>
        </div>
      </div>

      <div class="titlebar-actions">
        <div class="status-pill" id="header-status" data-state="checking" aria-live="polite">
          <span class="status-pill__dot"></span>
          <span id="header-status-text" data-i18n="titlebar.checking"></span>
        </div>
        <div class="lang-switch" role="group" data-i18n-aria="titlebar.language">
          <button class="lang-switch__button" type="button" data-lang="en" aria-pressed="false">EN</button>
          <button class="lang-switch__button" type="button" data-lang="ru" aria-pressed="false">RU</button>
        </div>
      </div>
    </header>

    <main class="main">
      <section class="hero">
        <div class="hero-copy">
          <p class="eyebrow"><span class="eyebrow__line"></span><span data-i18n="hero.kicker"></span></p>
          <h1 class="hero-title" data-i18n="hero.title"></h1>
          <p class="hero-subtitle" data-i18n="hero.subtitle"></p>
          <p class="hero-note">${icon("shield", 15)}<span data-i18n="hero.footnote"></span></p>
        </div>

        <div class="hero-visual" aria-hidden="true">
          <div class="orbit orbit--outer"></div>
          <div class="orbit orbit--middle"></div>
          <div class="orbit orbit--inner"></div>
          <div class="hero-orb">
            <span class="chrome-mark chrome-mark--hero"></span>
            <span class="hero-orb__glow"></span>
          </div>
          <div class="floating-chip floating-chip--zero"><strong>0 MB</strong><span data-i18n="zero.metricLabel"></span></div>
          <div class="floating-chip floating-chip--native"><span class="native-dot"></span>macOS native</div>
        </div>
      </section>

      <section class="control-grid">
        <article class="glass chrome-card reveal" style="--reveal-delay: 40ms">
          <div class="card-header">
            <div class="card-heading">
              <span class="tile tile--chrome"><span class="chrome-mark chrome-mark--tile"></span></span>
              <div>
                <p class="card-eyebrow" data-i18n="chrome.eyebrow"></p>
                <h2 class="card-title">Google Chrome</h2>
              </div>
            </div>
            <button class="icon-button" id="refresh-status" type="button" data-i18n-aria="chrome.refresh" title="">
              ${icon("refresh", 17)}
            </button>
          </div>

          <p class="card-description" data-i18n="chrome.description"></p>

          <div class="chrome-status" id="chrome-status" data-state="checking" aria-live="polite">
            <div class="chrome-status__orb">
              <span class="chrome-status__halo"></span>
              <span class="chrome-mark chrome-mark--orb"></span>
            </div>
            <div class="chrome-status__copy">
              <div class="chrome-status__title-row">
                <span class="led"></span>
                <h3 id="status-title" data-i18n="chrome.statusCheckingTitle"></h3>
              </div>
              <p id="status-body" class="chrome-status__body" data-i18n="chrome.statusCheckingBody"></p>
              <div class="chrome-status__meta">
                <span id="chrome-version" data-i18n="common.notAvailable"></span>
                <span class="meta-separator"></span>
                <span id="last-checked" data-i18n="titlebar.checking"></span>
              </div>
            </div>
          </div>

          <div class="action-row">
            <button class="button button--primary" id="restart-chrome" type="button">
              <span class="button__icon">${icon("restart", 17)}</span>
              <span class="button__label" id="restart-label" data-i18n="chrome.restart"></span>
            </button>
            <button class="button button--secondary" id="test-profile" type="button">
              <span class="button__icon">${icon("flask", 17)}</span>
              <span class="button__label" id="test-label" data-i18n="chrome.testProfile"></span>
            </button>
          </div>

          <p class="hint"><span class="hint__icon">${icon("info", 14)}</span><span data-i18n="chrome.testHint"></span></p>
        </article>

        <aside class="glass language-card reveal" style="--reveal-delay: 90ms">
          <div class="card-header">
            <div class="card-heading">
              <span class="tile tile--violet">${icon("globe", 20)}</span>
              <div>
                <p class="card-eyebrow" data-i18n="language.eyebrow"></p>
                <h2 class="card-title" data-i18n="language.title"></h2>
              </div>
            </div>
          </div>

          <p class="card-description" data-i18n="language.description"></p>

          <div class="locale-strip">
            <div>
              <span class="locale-strip__label" data-i18n="language.systemLocale"></span>
              <strong class="locale-strip__value" id="locale-value">—</strong>
            </div>
            <span class="auto-badge"><span class="auto-badge__dot"></span><span data-i18n="language.autoDetected"></span></span>
          </div>

          <div class="language-choices">
            <button class="language-choice" type="button" data-lang="en" aria-pressed="false">
              <span class="language-choice__code">EN</span>
              <span class="language-choice__name" data-i18n="language.english"></span>
              <span class="language-choice__check">${icon("check", 15)}</span>
            </button>
            <button class="language-choice" type="button" data-lang="ru" aria-pressed="false">
              <span class="language-choice__code">RU</span>
              <span class="language-choice__name" data-i18n="language.russian"></span>
              <span class="language-choice__check">${icon("check", 15)}</span>
            </button>
          </div>

          <div class="footprint">
            <div class="footprint__metric">0<span>MB</span></div>
            <div>
              <strong data-i18n="zero.title"></strong>
              <p data-i18n="zero.quitHint"></p>
            </div>
          </div>
        </aside>
      </section>

      <section class="roadmap glass reveal" style="--reveal-delay: 140ms">
        <div class="roadmap__intro">
          <p class="card-eyebrow" data-i18n="modules.kicker"></p>
          <h2 data-i18n="modules.title"></h2>
          <p data-i18n="modules.description"></p>
        </div>
        <div class="roadmap__items">
          <div class="roadmap-item">
            <span class="roadmap-item__icon">${icon("spark", 17)}</span>
            <div><strong data-i18n="modules.icon.title"></strong><p data-i18n="modules.icon.body"></p></div>
          </div>
          <div class="roadmap-item">
            <span class="roadmap-item__icon">${icon("sliders", 17)}</span>
            <div><strong data-i18n="modules.policies.title"></strong><p data-i18n="modules.policies.body"></p></div>
          </div>
          <div class="roadmap-item">
            <span class="roadmap-item__icon">${icon("broom", 17)}</span>
            <div><strong data-i18n="modules.cleanup.title"></strong><p data-i18n="modules.cleanup.body"></p></div>
          </div>
          <div class="roadmap-item">
            <span class="roadmap-item__icon">${icon("tab", 17)}</span>
            <div><strong data-i18n="modules.newtab.title"></strong><p data-i18n="modules.newtab.body"></p></div>
          </div>
        </div>
      </section>

      <footer class="app-footer">
        <span class="app-footer__privacy">${icon("shield", 14)}<span data-i18n="footer.privacy"></span></span>
        <button class="quit-button" id="quit-app" type="button">${icon("power", 14)}<span data-i18n="footer.quit"></span></button>
      </footer>
    </main>

    <div class="toast" id="toast" role="status" aria-live="polite">
      <span class="toast__dot"></span>
      <span class="toast__message" id="toast-message"></span>
      ${icon("check", 15)}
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
  const statusCard = document.querySelector<HTMLElement>("#chrome-status");
  const title = document.querySelector<HTMLElement>("#status-title");
  const body = document.querySelector<HTMLElement>("#status-body");
  const version = document.querySelector<HTMLElement>("#chrome-version");
  const checked = document.querySelector<HTMLElement>("#last-checked");
  const restartLabel = document.querySelector<HTMLElement>("#restart-label");

  const checking = chrome === null;
  const running = chrome?.running ?? false;
  const state = checking ? "checking" : running ? "running" : "closed";

  for (const element of [header, statusCard]) {
    if (!element) continue;
    element.dataset.state = state;
  }

  if (headerText) {
    headerText.textContent = t(
      checking
        ? "titlebar.checking"
        : running
          ? "titlebar.chromeRunning"
          : "titlebar.chromeClosed",
    );
  }

  if (title) {
    title.textContent = t(
      checking
        ? "chrome.statusCheckingTitle"
        : running
          ? "chrome.statusRunningTitle"
          : "chrome.statusClosedTitle",
    );
  }

  if (body) {
    body.textContent = t(
      checking
        ? "chrome.statusCheckingBody"
        : running
          ? "chrome.statusRunningBody"
          : "chrome.statusClosedBody",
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

  if (restartLabel) {
    restartLabel.textContent =
      busy === "restart"
        ? t("chrome.restarting")
        : running
          ? t("chrome.restart")
          : t("chrome.open");
  }

  const testLabel = document.querySelector<HTMLElement>("#test-label");
  if (testLabel) {
    testLabel.textContent = busy === "test" ? t("chrome.launchingTest") : t("chrome.testProfile");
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

  if (busy === "test" || busy === "restart") {
    const activeButton = busy === "restart" ? restartButton : testButton;
    const label = activeButton?.querySelector<HTMLElement>(".button__label");
    if (activeButton && label && !activeButton.querySelector(".spinner")) {
      const spinner = document.createElement("span");
      spinner.className = "spinner";
      spinner.setAttribute("aria-hidden", "true");
      activeButton.insertBefore(spinner, label);
    }
  } else {
    for (const spinner of document.querySelectorAll(".spinner")) spinner.remove();
  }
}

function updateLocale(): void {
  const value = document.querySelector<HTMLElement>("#locale-value");
  if (value) value.textContent = systemLocale;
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
  document.querySelector<HTMLButtonElement>("#quit-app")?.addEventListener("click", () => {
    void quitChromify();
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
