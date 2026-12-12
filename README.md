# Chromify

A small, native macOS utility that makes Google Chrome quieter without extensions, daemons or an account. Chromify is built with Tauri 2 and a hand-written TypeScript/HTML/CSS frontend.

![Chromify — AI in Chrome and search engines & !bangs](docs/screenshots/stage-4-en.png)

## What it does

- **Chrome icon** — drop a PNG, JPG, WebP or ICNS image, preview it as a macOS squircle and apply it to Chrome. Chromify writes the `Icon\r` resource and the Finder custom-icon flag; if macOS App Management blocks the write it retries through an administrator prompt, and only on refusal offers “Copy squircle & open Get Info” as a manual fallback. “Restore Native” removes `Icon\r` and clears the flag. The bundle signature and `app.icns` are never modified.
- **Interface and browser elements** — turn off Google Lens and in-product promos.
- **Privacy, speed and battery** — stop background mode, telemetry and insecure HTTP.
- **AI in Chrome** — eight independent switches, all off by default: AI Mode button, Gemini, the on-device model, Help me write, AI history search, tab comparison, theme generation and AI in DevTools. Chromify never sets the blanket `GenAiDefaultSettings` policy, so unselected features stay untouched.
- **Search engines & !bangs** — a searchable list of 40 ready-made keywords (`!yt`, `!gh`, `!w`, …) plus your own entries. Selected keywords are written to Chrome’s own SQLite `keywords` table in the detected active profile, so typing `!yt Tab query` works in the native address bar. No extension is involved.
- **Cache cleanup** — shows real profile sizes, names the active profile and removes browser/media cache and Service Worker storage only. Cookies, bookmarks, history, passwords and extensions are never touched.
- **Reset** — restores every policy Chromify changed, deletes only Chromify’s search keywords and brings back the native Chrome icon.

Every switch and card has a `?` tooltip in English and Russian. The interface follows the macOS locale and can be switched instantly between EN and RU.

## Safety model

- Policies live in the user domain `com.google.Chrome` and are applied on the next Chrome launch. Chrome labels local keys from `com.google.Chrome.plist` as “Managed by your organization”; this is normal for any local policy, involves no server or remote access, and “Reset All” removes it completely.
- Before the first change Chromify backs up the policy domain to `~/.config/chromify/backup.plist`, and Chrome’s `Web Data` database to `~/.config/chromify/Web Data.bak`.
- Search keywords are written only while Chrome is closed. If Chrome is running, applying is blocked and the UI asks you to quit or restart it.
- The active profile is read from `Local State` (`last_used`, then `last_active_profiles`, then `info_cache`) and both bangs and cache operate on it instead of a hardcoded `Default`.
- Chromify rows in `keywords` use the Chrome 158 schema (`keyword`, `is_active=1`, `safe_for_autoreplace=0`, a valid URL and `short_name`, a UUID `sync_guid`) and are marked with `originating_url='chromify://bang'`. A keyword you created yourself is never overwritten, and reset removes only Chromify rows.
- Icon changes request administrator rights only after the normal write is refused by macOS App Management; no policy or signature inside the bundle is altered.
- Cache cleanup is limited to the categories above and is blocked while Chrome is running.
- No network requests, analytics or background processes.

## Requirements

- macOS 12 or newer (Apple Silicon build)
- Google Chrome installed in `/Applications`
- For development: Node.js 20+, Rust (stable) and Xcode Command Line Tools

## Development

```bash
npm install
npm test              # builds the frontend and runs the Node test suite
cd src-tauri && cargo test
npx tauri dev         # run the desktop app
```

Build the release app and DMG:

```bash
npx tauri build
```

The unsigned local build is signed ad hoc. To use a local signing identity, change `bundle.macOS.signingIdentity` in `src-tauri/tauri.conf.json`.

### Test hooks

Some ignored Rust tests run against isolated copies instead of your real profile:

| Variable | Purpose |
| --- | --- |
| `CHROMIFY_CHROME_APP` | Bundle used by the live icon test |
| `CHROMIFY_CHROME_ROOT` | Chrome user-data root for policy/bangs live tests |
| `CHROMIFY_CONFIG_DIR` | Isolated Chromify config folder |
| `CHROMIFY_LIVE_ROOT` | Profile copy used by the live cache test |
| `CHROMIFY_NO_ADMIN` | Skips the administrator prompt in icon tests |

Example:

```bash
CHROMIFY_CHROME_ROOT=/tmp/chromify-test-profile \
CHROMIFY_CONFIG_DIR=/tmp/chromify-test-config \
cargo test live_bangs_roundtrip -- --ignored --nocapture
```

## Project layout

```
src/                     frontend (TypeScript, CSS, EN/RU dictionaries)
src-tauri/src/icon.rs    squircle rendering, native icon apply/restore
src-tauri/src/policies.rs policies, backup and reset
src-tauri/src/bangs.rs   built-in/custom keywords and SQLite writes
src-tauri/src/profile.rs active Chrome profile detection from Local State
src-tauri/src/cache.rs   profile scan and safe cache cleanup
src-tauri/src/chrome.rs  Chrome status, restart, test profile
docs/PROGRESS.md         detailed stage-by-stage engineering log
```

## Current build

- `Chromify.app` — macOS Apple Silicon, ad-hoc signed (`codesign -s -`)
- `Chromify-macOS-AppleSilicon.dmg` — SHA-256 `b9424438a807788faa99060ec719efb1e05d01a9a8d444c9f01a0fd8f72f6458`
- `docs/screenshots/stage-4-en.png`, `docs/screenshots/stage-4-ru.png`

Chromify is an independent local tool and is not affiliated with Google.

---

# Chromify (по-русски)

Небольшая нативная утилита для macOS, которая делает Google Chrome тише — без расширений, фоновых демонов и аккаунтов. Написана на Tauri 2 с собственным интерфейсом на TypeScript/HTML/CSS.

![Chromify — «ИИ в Chrome» и «Поисковики и !бэнги»](docs/screenshots/stage-4-ru.png)

## Что умеет

- **Иконка Chrome** — перетащите PNG, JPG, WebP или ICNS, посмотрите предпросмотр в виде macOS-сквиркла и примените. Chromify записывает ресурс `Icon\r` и флаг кастомной иконки Finder; если macOS App Management блокирует запись, он повторяет её через запрос прав администратора, и только при отказе предлагает «Скопировать squircle и открыть Cmd + I». «Вернуть родную» удаляет `Icon\r` и снимает флаг. Подпись bundle и `app.icns` не меняются.
- **Интерфейс и элементы браузера** — отключает Google Lens и промо.
- **Приватность, скорость и батарея** — фоновая работа, телеметрия и небезопасный HTTP.
- **ИИ в Chrome** — восемь независимых переключателей, все выключены по умолчанию: кнопка «Режим ИИ», Gemini, локальная модель, «Помогите написать», ИИ-поиск по истории, сравнение вкладок, генерация тем и ИИ в DevTools. Chromify не ставит общий `GenAiDefaultSettings`, поэтому неотмеченные функции остаются как были.
- **Поисковики и !бэнги** — список из 40 готовых ключей (`!yt`, `!gh`, `!w`, …) с поиском и своими записями. Выбранные ключи записываются в родную SQLite-таблицу Chrome `keywords` в определённом активном профиле, поэтому в адресной строке работает `!yt Tab запрос`. Расширение не нужно.
- **Очистка кэша** — показывает реальные размеры профилей, имя активного профиля и удаляет только кэш браузера/медиа и Service Worker. Cookies, закладки, история, пароли и расширения не затрагиваются.
- **Сброс** — возвращает каждую изменённую политику, удаляет только ключи Chromify и восстанавливает родную иконку.

У каждой карточки и переключателя есть подсказка `?` на английском и русском. Язык определяется по локали macOS и переключается мгновенно.

## Модель безопасности

- Политики хранятся в пользовательском домене `com.google.Chrome` и применяются при следующем запуске Chrome. Локальные ключи из `com.google.Chrome.plist` Chrome помечает как «Управляется вашей организацией» — это нормально для любой локальной политики, не требует сервера и удалённого доступа, а «Сбросить всё» полностью убирает пометку.
- Перед первым изменением Chromify сохраняет домен политик в `~/.config/chromify/backup.plist`, а базу `Web Data` — в `~/.config/chromify/Web Data.bak`.
- Ключи поисковиков пишутся только при закрытом Chrome. Если браузер запущен, запись блокируется, а интерфейс предлагает закрыть или перезапустить его.
- Активный профиль читается из `Local State` (`last_used`, затем `last_active_profiles`, затем `info_cache`); бэнги и кэш работают с ним, а не с жёстко заданным `Default`.
- Строки Chromify в `keywords` используют схему Chrome 158 (`keyword`, `is_active=1`, `safe_for_autoreplace=0`, корректные URL и `short_name`, UUID в `sync_guid`) и помечаются `originating_url='chromify://bang'`. Созданный вами ключ никогда не перезаписывается, а сброс удаляет только строки Chromify.
- Права администратора запрашиваются только после того, как обычную запись иконки блокирует macOS App Management; политики и подпись внутри bundle не меняются.
- Очистка кэша ограничена перечисленными категориями и блокируется при запущенном Chrome.
- Никаких сетевых запросов, аналитики и фоновых процессов.

## Требования

- macOS 12 или новее (сборка для Apple Silicon)
- Google Chrome в `/Applications`
- Для разработки: Node.js 20+, Rust (stable) и Xcode Command Line Tools

## Разработка

```bash
npm install
npm test              # сборка фронтенда и тесты Node
cd src-tauri && cargo test
npx tauri dev         # запуск приложения
```

Релизная сборка приложения и DMG:

```bash
npx tauri build
```

Локальная сборка подписывается ad hoc. Для своего сертификата измените `bundle.macOS.signingIdentity` в `src-tauri/tauri.conf.json`.

### Тестовые переменные

Часть игнорируемых Rust-тестов работает на изолированных копиях, а не на вашем профиле:

| Переменная | Назначение |
| --- | --- |
| `CHROMIFY_CHROME_APP` | Bundle для живого теста иконки |
| `CHROMIFY_CHROME_ROOT` | Корень данных Chrome для тестов политик и бэнгов |
| `CHROMIFY_CONFIG_DIR` | Отдельная папка конфигурации Chromify |
| `CHROMIFY_LIVE_ROOT` | Копия профиля для живого теста кэша |
| `CHROMIFY_NO_ADMIN` | Пропускает запрос прав администратора в тестах иконки |

Пример:

```bash
CHROMIFY_CHROME_ROOT=/tmp/chromify-test-profile \
CHROMIFY_CONFIG_DIR=/tmp/chromify-test-config \
cargo test live_bangs_roundtrip -- --ignored --nocapture
```

## Структура проекта

```
src/                     фронтенд (TypeScript, CSS, словари EN/RU)
src-tauri/src/icon.rs    отрисовка сквиркла, установка и возврат иконки
src-tauri/src/policies.rs политики, бекап и сброс
src-tauri/src/bangs.rs   встроенные и свои ключи, запись в SQLite
src-tauri/src/profile.rs определение активного профиля Chrome из Local State
src-tauri/src/cache.rs   сканирование профилей и безопасная очистка
src-tauri/src/chrome.rs  статус Chrome, перезапуск, тестовый профиль
docs/PROGRESS.md         подробный журнал этапов разработки
```

## Текущая сборка

- `Chromify.app` — macOS Apple Silicon, подпись ad hoc (`codesign -s -`)
- `Chromify-macOS-AppleSilicon.dmg` — SHA-256 `b9424438a807788faa99060ec719efb1e05d01a9a8d444c9f01a0fd8f72f6458`
- `docs/screenshots/stage-4-en.png`, `docs/screenshots/stage-4-ru.png`

Chromify — независимая локальная утилита, не связанная с Google.
