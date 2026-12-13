# Chromify

**English** · [Русский](#chromify-по-русски)

**A lightweight native macOS tweaker for Google Chrome to strip away AI clutter and customize the browser to your liking.**
Chromify brings essential Chrome customization into one clean window: selectively turn off built-in AI features and interface clutter (Google Lens, promos), tighten privacy and save battery (HTTPS-Only, no background running, no telemetry), wipe gigabytes of Service Worker cache without touching passwords or bookmarks, set a custom Dock icon, and add quick `!bangs` (`!yt`, `!gh`, `!w`) straight to your native Chrome profile — using zero background RAM when closed.

![macOS Apple Silicon](https://img.shields.io/badge/macOS-Apple%20Silicon-111111?style=flat-square)
![Tauri 2 / Rust](https://img.shields.io/badge/Tauri%202-Rust-24C8DB?style=flat-square)
![MIT](https://img.shields.io/badge/license-MIT-3DA639?style=flat-square)

<img src="docs/screenshots/stage-8-en.png" width="420" alt="Chromify EN" />

## What it does

- **Chrome policies.** Fourteen independent switches for interface, privacy and AI features. Everything starts off, so a fresh install changes nothing. AI features are controlled one by one; Chromify never sets the blanket `GenAiDefaultSettings` policy.
- **Chrome icon.** Drop a PNG, JPG, WebP or ICNS file, preview it as a macOS squircle and apply it. “Restore native” removes the custom icon. If macOS blocks the write, Chromify offers an administrator prompt and a manual Finder fallback.
- **Cache cleanup.** Shows the active profile and removes browser/media cache plus Service Worker storage. Cookies, history, bookmarks, passwords and extensions are untouched.
- **Search keywords (!bangs).** Forty built-in keywords (`!yt`, `!gh`, `!w`, …) and your own entries, written to Chrome’s native `keywords` database. Chromify remembers the selected list in `~/.config/chromify/profile-state.json`; if keywords disappear, the card reports how many and restores them in one click.
- **Optional background check.** An off-by-default LaunchAgent compares the saved keywords with Chrome every six hours, sends one macOS notification per new discrepancy and exits. No tray icon, no window.
- **Reset.** Removes Chromify’s policy keys, search keywords and LaunchAgent, and restores the native Chrome icon.

Every setting has an English and Russian `?` tooltip. The interface follows the macOS locale and switches between EN and RU instantly.

## Install

1. Open `Chromify-macOS-AppleSilicon.dmg` and drag **Chromify** to **Applications**.
2. Remove the quarantine flag from the ad-hoc build:

   ```bash
   xattr -cr /Applications/Chromify.app
   ```

3. Open Chromify. macOS may still ask you to confirm the first launch.

Chromify is not notarized. The build is signed ad hoc (`codesign -s -`), so Gatekeeper will not treat it like a Mac App Store app.

## Limitations

- **Apple Silicon only.** The published DMG is an `arm64` build; there is no Intel or universal binary.
- **“Managed by your organization.”** Local policies in `com.google.Chrome` make Chrome show this notice. It is expected for any local policy, involves no server or remote management, and disappears after **Reset All**.
- **Icon permissions.** Replacing Chrome’s icon depends on macOS App Management. The normal write may be blocked; Chromify then asks for administrator access, and if that is refused it offers the manual Get Info fallback. Quit Chrome fully with **Cmd + Q** before applying or restoring the icon, then open it again.
- **Chrome Sync.** The optional “Stop Sync from overwriting preferences” switch excludes only the Preferences data type. It does not disable Sync, and bookmarks, passwords and tabs keep syncing. Chromify never sets `SyncDisabled`.
- **Background check.** The optional LaunchAgent is off by default, runs every six hours from a fixed `/Applications/Chromify.app` path and is not yet proven over long periods. It sends at most one notification for the same set of missing keywords.
- **Chrome must be closed for writes.** Applying or resetting keywords and cleaning cache is blocked while Chrome runs. One-click restore quits Chrome gracefully, waits up to 10 seconds and never sends `SIGKILL`; if Chrome does not close, the database is left untouched. Policy changes apply on the next Chrome launch.
- **Chrome versions vary.** The policy set is tested against Chrome 158. Google can add, rename or drop policies in other versions.
- **No network.** Chromify makes no network requests and has no analytics or telemetry.

## Build from source

Requirements: macOS 12+, Node.js 20+, stable Rust, Xcode Command Line Tools and Google Chrome in `/Applications`.

```bash
npm install
npm test
cd src-tauri && cargo test && cd ..
npx tauri build
```

The app is written to `src-tauri/target/release/bundle/macos/Chromify.app` and the DMG to `src-tauri/target/release/bundle/dmg/`. The frontend can be rebuilt alone with `npm run build`; `npx tauri dev` starts a development window.

Some ignored Rust tests run against copies of a real profile. Useful variables:

| Variable | Purpose |
| --- | --- |
| `CHROMIFY_CHROME_ROOT` | Chrome user-data root for policy/bangs tests |
| `CHROMIFY_CONFIG_DIR` | Isolated Chromify config folder |
| `CHROMIFY_CHROME_APP` | Bundle used by the live icon test |
| `CHROMIFY_LIVE_ROOT` | Profile copy used by the live cache test |
| `CHROMIFY_NO_ADMIN` | Skips the administrator prompt in icon tests |

## Rollback

Use **Reset All** in Chromify. It removes every policy key Chromify added, deletes only its own keyword rows, unloads and removes the LaunchAgent, and restores the native Chrome icon.

Before the first policy change Chromify saves a backup to `~/.config/chromify/backup.plist`; before editing keywords it keeps `~/.config/chromify/Web Data.bak`. To remove the app completely, run Reset All, quit Chromify, delete `/Applications/Chromify.app` and optionally delete `~/.config/chromify`.

## Project layout

```
src/                     TypeScript frontend and EN/RU dictionaries
src-tauri/src/icon.rs    squircle rendering and native icon apply/restore
src-tauri/src/policies.rs policies, backup and reset
src-tauri/src/bangs.rs   built-in/custom keywords and SQLite writes
src-tauri/src/profile.rs active Chrome profile detection
src-tauri/src/cache.rs   profile scan and cache cleanup
src-tauri/src/chrome.rs  Chrome status, restart, graceful quit and launch
src-tauri/src/state.rs   local snapshot and background-check state
src-tauri/src/sync_agent.rs optional LaunchAgent and --check-sync
docs/PROGRESS.md         engineering log
```

Chromify is an independent local tool and is not affiliated with Google.

## License

MIT. See [LICENSE](LICENSE).

---

# Chromify (по-русски)

[English](#chromify) · **Русский**

**Лёгкий нативный твикер для Google Chrome на macOS, с помощью которого можно убрать лишний ИИ-слоп и настроить браузер под себя.**
Chromify объединяет главные настройки Chrome в одном чистом окне: можно выборочно отключить встроенные ИИ-функции и лишние элементы интерфейса (Google Lens, промо-подсказки), усилить приватность и сэкономить заряд батареи (HTTPS-Only, запрет фоновой работы и телеметрии), очистить гигабайты кэша Service Worker без потери паролей и закладок, поставить свою иконку в Dock и добавить быстрые `!бэнги` (`!yt`, `!gh`, `!ya`) прямо в родной профиль Chrome — приложение не висит в фоне и не тратит память после закрытия.

<img src="docs/screenshots/stage-8-ru.png" width="420" alt="Chromify RU" />

## Что умеет

- **Политики Chrome.** Четырнадцать независимых переключателей для интерфейса, приватности и ИИ. По умолчанию всё выключено, поэтому свежая установка ничего не меняет. Функции ИИ отключаются по одной; общий `GenAiDefaultSettings` Chromify не выставляет.
- **Иконка Chrome.** Перетащите PNG, JPG, WebP или ICNS, посмотрите сквиркл и примените. «Вернуть родную» удаляет кастомную иконку. Если macOS блокирует запись, Chromify предлагает запрос прав администратора и ручной вариант через Finder.
- **Очистка кэша.** Показывает активный профиль и удаляет кэш браузера/медиа и Service Worker. Cookies, история, закладки, пароли и расширения не затрагиваются.
- **Поисковые ключи (!бэнги).** Сорок готовых ключей (`!yt`, `!gh`, `!w`, …) и свои записи, которые пишутся в родную базу Chrome `keywords`. Выбранный список запоминается в `~/.config/chromify/profile-state.json`; если ключи пропали, карточка показывает их число и восстанавливает в один клик.
- **Опциональная фоновая проверка.** Выключенный по умолчанию LaunchAgent раз в шесть часов сверяет сохранённые ключи с Chrome, отправляет одно уведомление macOS на новое расхождение и выходит. Без значка в трее и без окна.
- **Сброс.** Удаляет ключи политик Chromify, его поисковые ключи и LaunchAgent, а также возвращает родную иконку Chrome.

У каждой настройки есть подсказка `?` на английском и русском. Язык интерфейса следует локали macOS и переключается между EN и RU мгновенно.

## Установка

1. Откройте `Chromify-macOS-AppleSilicon.dmg` и перетащите **Chromify** в **Applications**.
2. Снимите карантин с ad-hoc сборки:

   ```bash
   xattr -cr /Applications/Chromify.app
   ```

3. Запустите Chromify. macOS всё равно может попросить подтвердить первый запуск.

Приложение не нотаризовано. Сборка подписана ad hoc (`codesign -s -`), поэтому Gatekeeper не считает её приложением из Mac App Store.

## Ограничения

- **Только Apple Silicon.** Опубликованный DMG — сборка `arm64`; Intel и universal-бинарника нет.
- **«Управляется вашей организацией».** Из-за локальных политик в `com.google.Chrome` Chrome показывает эту плашку. Так бывает с любой локальной политикой: сервера и удалённого управления здесь нет, а после **«Сбросить всё»** плашка исчезает.
- **Права на иконку.** Замена иконки Chrome зависит от macOS App Management. Обычная запись может быть заблокирована; тогда Chromify запрашивает права администратора, а при отказе предлагает ручной вариант через «Информацию» Finder. Перед сменой или возвратом иконки полностью закройте Chrome через **Cmd + Q**, затем откройте снова.
- **Chrome Sync.** Необязательный переключатель «Не давать Sync перезаписывать настройки» исключает только тип данных «Настройки». Он не отключает Sync: закладки, пароли и вкладки синхронизируются дальше. `SyncDisabled` Chromify не выставляет.
- **Фоновая проверка.** Опциональный LaunchAgent выключен по умолчанию, запускается раз в шесть часов по фиксированному пути `/Applications/Chromify.app` и ещё не проверен на длинной дистанции. На один и тот же набор пропавших ключей приходит не больше одного уведомления.
- **Chrome должен быть закрыт для записи.** Применение и сброс ключей, а также очистка кэша блокируются при запущенном Chrome. Восстановление в один клик мягко закрывает Chrome, ждёт до 10 секунд и никогда не посылает `SIGKILL`; если Chrome не закрылся, база остаётся нетронутой. Политики применяются при следующем запуске Chrome.
- **Версии Chrome различаются.** Набор политик проверен на Chrome 158. Google может добавлять, переименовывать и убирать политики в других версиях.
- **Без сети.** Chromify не делает сетевых запросов, не собирает аналитику и телеметрию.

## Сборка из исходников

Нужны macOS 12+, Node.js 20+, стабильный Rust, Xcode Command Line Tools и Google Chrome в `/Applications`.

```bash
npm install
npm test
cd src-tauri && cargo test && cd ..
npx tauri build
```

Приложение появится в `src-tauri/target/release/bundle/macos/Chromify.app`, DMG — в `src-tauri/target/release/bundle/dmg/`. Только фронтенд пересобирается командой `npm run build`; `npx tauri dev` запускает окно разработки.

Часть игнорируемых Rust-тестов работает на копиях реального профиля. Полезные переменные:

| Переменная | Назначение |
| --- | --- |
| `CHROMIFY_CHROME_ROOT` | Корень данных Chrome для тестов политик и бэнгов |
| `CHROMIFY_CONFIG_DIR` | Отдельная папка конфигурации Chromify |
| `CHROMIFY_CHROME_APP` | Bundle для живого теста иконки |
| `CHROMIFY_LIVE_ROOT` | Копия профиля для живого теста кэша |
| `CHROMIFY_NO_ADMIN` | Пропускает запрос прав администратора в тестах иконки |

## Откат

Нажмите **«Сбросить всё»** в Chromify. Приложение удалит все добавленные им ключи политик, только свои строки поисковых ключей, выгрузит и удалит LaunchAgent и вернёт родную иконку Chrome.

Перед первым изменением политик Chromify сохраняет резервную копию в `~/.config/chromify/backup.plist`; перед правкой ключей — `~/.config/chromify/Web Data.bak`. Чтобы удалить приложение полностью, нажмите «Сбросить всё», закройте Chromify, удалите `/Applications/Chromify.app` и при желании `~/.config/chromify`.

## Структура проекта

```
src/                     фронтенд на TypeScript и словари EN/RU
src-tauri/src/icon.rs    отрисовка сквиркла, установка и возврат иконки
src-tauri/src/policies.rs политики, резервная копия и сброс
src-tauri/src/bangs.rs   встроенные и свои ключи, запись в SQLite
src-tauri/src/profile.rs определение активного профиля Chrome
src-tauri/src/cache.rs   сканирование профилей и очистка кэша
src-tauri/src/chrome.rs  статус Chrome, перезапуск, мягкое закрытие и запуск
src-tauri/src/state.rs   локальный снимок и состояние фоновой проверки
src-tauri/src/sync_agent.rs опциональный LaunchAgent и --check-sync
docs/PROGRESS.md         журнал разработки
```

Chromify — независимая локальная утилита, не связанная с Google.

## Лицензия

MIT. См. [LICENSE](LICENSE).
