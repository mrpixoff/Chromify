<div align="center">

<a href="#english"><b>English</b></a> · <a href="#russian"><b>Русский</b></a>

</div>

---

<a id="english"></a>

## English

<p align="center">
  <img src="docs/banners/chromify-hero.svg" alt="Chromify — native Google Chrome tweaker for macOS" width="100%" />
</p>

<p align="center">
  <code>v0.2.2</code> · macOS 12+ (Apple Silicon) · MIT · <a href="https://github.com/mrpixoff/Chromify/releases">Releases</a>
</p>

**A lightweight native macOS tweaker for Google Chrome to strip away AI clutter and make the browser behave the way you want.**
Chromify gathers the settings worth changing into one compact window: four Chrome resource modes (including Apple Silicon core hints and 10-minute tab sleep), privacy and battery policies, Google background-agent control, a site-permission audit, a one-off clean window, profile selection, a visual editor for `!bangs` with JSON export/import, cache cleanup and a Dock icon of your choice — all with zero background RAM when closed.

![macOS Apple Silicon](https://img.shields.io/badge/macOS-Apple%20Silicon-111111?style=flat-square)
![Tauri 2 / Rust](https://img.shields.io/badge/Tauri%202-Rust-24C8DB?style=flat-square)
![MIT](https://img.shields.io/badge/license-MIT-3DA639?style=flat-square)

### What's new in v0.2.2

- **Bang editing and renaming fixed.** The edit form stays stable while typing, validates the keyword, name and URL, shows clear localized errors and prevents duplicate keywords. Arrow keys (`←`, `→`) and `Home`/`End` now move the caret inside the bang keyword field, and the field itself is wider and easier to read.
- **Transparent background flicker fixed.** Scrolling no longer repaints or flickers the translucent window background.
- **No more ellipsis truncation.** Descriptions, subtitles and labels in both English and Russian now wrap onto new lines in full, with no `…` clipping.
- **UI polish.** Improved scrolling through nested lists and other small visual fixes.

### What was new in 0.2.1

- **Strict Chrome profile isolation.** Bangs, permissions, cache cleanup, the background sync check, backups and restore now follow the selected profile consistently. Invalid, escaping or symlinked profile paths are rejected before any file is touched.
- **Safe backups and restore with rollback.** Backups are validated before use, restores stage both files before committing, keep a safety copy of the current state, and roll back if `Web Data` cannot be replaced. Missing databases and corrupt files are reported explicitly.
- **Clear message when Chrome is running.** Search-engine updates and backup actions check whether Chrome is running before opening `Web Data` or creating a backup, and show a simple localized message instead of raw SQLite details.
- **State protected from races.** Concurrent config writes are serialized, snapshot state is stored per Chrome profile, and every command reports real errors instead of silently continuing with a partial result.

### What it does

- **Chrome policies.** Seventeen independent switches for interface, privacy and AI. Everything starts off, so a fresh install changes nothing. AI features are controlled one by one; Chromify never sets the blanket `GenAiDefaultSettings` policy.
- **Resource modes.** A separate four-position switch for memory, battery and core scheduling: policies are written to `com.google.Chrome`, the selected mode is saved in `~/.config/chromify/profile-state.json`, and running renderer processes get a scheduler hint immediately.
- **Chrome icon.** Drop a PNG, JPG, WebP or ICNS file, preview it as a macOS squircle and apply it. “Restore native” removes the custom icon. If macOS blocks the write, Chromify explains why and offers a manual Finder fallback.
- **Cache cleanup.** Shows the active profile and removes browser/media cache plus Service Worker storage. Cookies, history, bookmarks, passwords and extensions are untouched.
- **Search keywords (!bangs).** Forty built-in keywords (`!yt`, `!gh`, `!w`, …) and your own entries, written to Chrome’s native `keywords` database. Chromify remembers the selected list; if keywords disappear, the card reports how many and restores them in one click.
- **Optional background check.** An off-by-default LaunchAgent compares the saved keywords with Chrome every six hours, sends one macOS notification per new discrepancy and exits. No tray icon, no window.
- **Reset.** Removes Chromify’s policy keys and resource mode, restores Google agents, removes its search keywords and background check, and returns the native Chrome icon.

Every setting has an English and Russian `?` tooltip. The interface follows the macOS locale and switches between EN and RU instantly.

### Screenshots

<p align="center">
  <img src="docs/screenshots/v0.2.0-en.png" width="520" alt="Chromify in English: resource modes, Chrome icon and policy switches" />
</p>

### Install

1. Download `Chromify-macOS-AppleSilicon.dmg` from the [latest release](https://github.com/mrpixoff/Chromify/releases/latest), open it and drag **Chromify** to **Applications**.
2. Remove the quarantine flag from the ad-hoc build:

   ```bash
   xattr -cr /Applications/Chromify.app
   ```

3. Open Chromify. macOS may still ask you to confirm the first launch.

Chromify is not notarized. The build is signed ad hoc (`codesign -s -`), so Gatekeeper will not treat it like a Mac App Store app.

### Limitations

- **Apple Silicon only.** The published DMG is an `arm64` build; there is no Intel or universal binary.
- **Resource modes need a restart for policies.** Scheduler hints (`taskpolicy`) apply immediately to running renderer processes, but Chrome reads `com.google.Chrome` policies on launch. Off and Max move renderers to P-cores, Eco to E-cores. **Reset All** returns the mode to Off.
- **“Managed by your organization.”** Local policies in `com.google.Chrome` make Chrome show this notice. It is expected for any local policy, involves no server or remote management, and disappears after **Reset All**.
- **Site permissions.** Revoking and resetting grants requires Chrome to be closed. Chromify removes only stored `Allow` grants for notifications, location, microphone and camera; explicit blocks and unrelated permission types are kept.
- **Google background agents.** Disabling renames matching `com.google.keystone.*` and `com.google.GoogleUpdater.*` plists and unloads them from `launchd`. Google software may reinstall or re-enable its updater later; Reset All restores every disabled plist.
- **Icon permissions.** Replacing Chrome’s icon depends on macOS App Management. The normal write may be blocked; Chromify then offers a manual Finder fallback. Quit Chrome fully with **Cmd + Q** before applying or restoring the icon.
- **Chrome Sync.** The optional “Stop Sync from overwriting preferences” switch excludes only the Preferences data type. It does not disable Sync, and bookmarks, passwords and tabs keep syncing. Chromify never sets `SyncDisabled`.
- **Background check.** The optional LaunchAgent is off by default, runs every six hours from a fixed `/Applications/Chromify.app` path and is not yet proven over long periods.
- **Chrome must be closed for writes.** Applying or resetting keywords, cleaning cache and changing site permissions are blocked while Chrome runs. One-click restore quits Chrome gracefully, waits up to 10 seconds and never sends `SIGKILL`; if Chrome does not close, the database is left untouched.
- **Profiles.** The picker appears when more than one Chrome profile exists. Changes go to the selected profile; Chrome’s own profile list and display names still come from `Local State`.
- **Chrome versions vary.** The policy set is tested against Chrome 159. Google can add, rename or drop policies in other versions.
- **No network.** Chromify makes no network requests and has no analytics or telemetry.

### Build from source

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
| `CHROMIFY_CHROME_ROOT` | Chrome user-data root for policy/bangs/permission tests |
| `CHROMIFY_CONFIG_DIR` | Isolated Chromify config folder |
| `CHROMIFY_LAUNCH_AGENTS_DIR` | Alternate LaunchAgents folder for Google-agent tests |
| `CHROMIFY_CHROME_APP` | Bundle used by the live icon test |
| `CHROMIFY_LIVE_ROOT` | Profile copy used by the live cache test |
| `CHROMIFY_NO_ADMIN` | Skips the administrator prompt in icon tests |

### Rollback

Use **Reset All** in Chromify. It removes every policy key Chromify added, returns the resource mode to Off, deletes only its own keyword rows, reloads disabled Google agents, unloads and removes the LaunchAgent, and restores the native Chrome icon.

Before the first policy change Chromify saves a backup to `~/.config/chromify/backup.plist`; before editing keywords, permissions or the icon it keeps per-profile `Web Data.bak`, `Preferences.bak` in `~/.config/chromify/backups/<profile>/` and icon backups. To remove the app completely, run Reset All, quit Chromify, delete `/Applications/Chromify.app` and optionally delete `~/.config/chromify`.

### Project layout

```
src/                          TypeScript frontend and EN/RU dictionaries
src-tauri/src/backup.rs       per-profile backups, SQLite snapshots and restore
src-tauri/src/icon.rs         squircle rendering and native icon apply/restore
src-tauri/src/policies.rs     policies, resource modes, backup and reset
src-tauri/src/chrome.rs       status, restart, renderer scheduling, ephemeral window
src-tauri/src/bangs.rs        built-in/custom keywords, editor, JSON, SQLite writes
src-tauri/src/profile.rs      profile list and active-profile selection
src-tauri/src/cache.rs        profile scan and cache cleanup
src-tauri/src/permissions.rs  site-permission audit and revoke
src-tauri/src/google_agents.rs Google LaunchAgent status and toggle
src-tauri/src/state.rs        local snapshot, resource mode and sync state
src-tauri/src/sync_agent.rs   optional LaunchAgent and --check-sync
docs/PROGRESS.md              engineering log
```

Chromify is an independent local tool and is not affiliated with Google.

### License

MIT. See [LICENSE](LICENSE).

---

<a id="russian"></a>

## Русский

<p align="center">
  <img src="docs/banners/chromify-hero.svg" alt="Chromify — нативный твикер Google Chrome для macOS" width="100%" />
</p>

<p align="center">
  <code>v0.2.2</code> · macOS 12+ (Apple Silicon) · MIT · <a href="https://github.com/mrpixoff/Chromify/releases">Релизы</a>
</p>

**Лёгкий нативный твикер для Google Chrome на macOS, с помощью которого можно убрать лишний ИИ-слоп и настроить браузер под себя.**
Chromify собирает полезные настройки в одном компактном окне: четыре режима ресурсов Chrome (включая подсказки планировщику ядер Apple Silicon и усыпление вкладок через 10 минут), политики приватности и батареи, управление фоновыми агентами Google, аудит разрешений сайтов, одноразовое чистое окно, выбор профиля, визуальный редактор `!бэнгов` с экспортом/импортом JSON, очистку кэша и свою иконку в Dock — и при этом не занимает память в фоне после закрытия.

### Что нового в v0.2.2

- **Исправлено редактирование и переименование !бэнгов.** Форма редактирования больше не сбрасывается при вводе, проверяет ключ, название и URL, показывает понятные локализованные ошибки и не даёт сохранить дубликат. Стрелки (`←`, `→`) и `Home`/`End` теперь перемещают курсор внутри поля ключа, а само поле стало шире и читаемее.
- **Устранено мерцание прозрачного фона.** Прокрутка больше не перерисовывает и не «мигает» полупрозрачным фоном окна.
- **Убраны обрезания текста троеточием.** Описания, подзаголовки и подписи в русской и английской версиях теперь переносятся на новые строки целиком, без обрезания `…`.
- **Косметические правки UI.** Улучшена прокрутка вложенных списков и другие мелкие визуальные исправления.

### Что было нового в 0.2.1

- **Строгая изоляция профилей Chrome.** Бэнги, разрешения, очистка кэша, фоновая проверка, бэкапы и восстановление теперь последовательно работают с выбранным профилем. Некорректные, выходящие за пределы папки и симлинковые пути профиля отклоняются до любых изменений файлов.
- **Безопасные бэкапы и восстановление с откатом.** Бэкапы проверяются до использования, восстановление сначала подготавливает оба файла, сохраняет страховочную копию текущего состояния и откатывает изменения, если `Web Data` не удалось заменить. Отсутствующая база и повреждённые файлы возвращают явную ошибку.
- **Понятное сообщение при открытом Chrome.** Обновление поисковиков и работа с бэкапами проверяют, запущен ли Chrome, до открытия `Web Data` и создания бэкапа, и показывают простое локализованное сообщение вместо технических деталей SQLite.
- **Защита состояния от гонок.** Одновременные записи конфигурации сериализуются, снимки состояния хранятся отдельно для каждого профиля Chrome, а команды сообщают реальные ошибки вместо частичного «успеха».

### Что умеет

- **Политики Chrome.** Семнадцать независимых переключателей для интерфейса, приватности и ИИ. По умолчанию всё выключено, поэтому свежая установка ничего не меняет. Функции ИИ отключаются по одной; общий `GenAiDefaultSettings` Chromify не выставляет.
- **Режимы ресурсов.** Отдельный переключатель на четыре положения для памяти, батареи и планировщика ядер: политики пишутся в `com.google.Chrome`, выбранный режим сохраняется в `~/.config/chromify/profile-state.json`, а запущенные рендер-процессы сразу получают подсказку планировщику.
- **Иконка Chrome.** Перетащите PNG, JPG, WebP или ICNS, посмотрите сквиркл и примените. «Вернуть родную» удаляет кастомную иконку. Если macOS блокирует запись, Chromify объясняет причину и предлагает ручной вариант через Finder.
- **Очистка кэша.** Показывает активный профиль и удаляет кэш браузера/медиа и Service Worker. Cookies, история, закладки, пароли и расширения не затрагиваются.
- **Поисковые ключи (!бэнги).** Сорок готовых ключей (`!yt`, `!gh`, `!w`, …) и свои записи, которые пишутся в родную базу Chrome `keywords`. Выбранный список запоминается; если ключи пропали, карточка показывает их число и восстанавливает в один клик.
- **Опциональная фоновая проверка.** Выключенный по умолчанию LaunchAgent раз в шесть часов сверяет сохранённые ключи с Chrome, отправляет одно уведомление macOS на новое расхождение и выходит. Без значка в трее и без окна.
- **Сброс.** Удаляет ключи политик Chromify и режим ресурсов, возвращает агентов Google, удаляет его поисковые ключи и фоновую проверку, а также возвращает родную иконку Chrome.

У каждой настройки есть подсказка `?` на английском и русском. Язык интерфейса следует локали macOS и переключается между EN и RU мгновенно.

### Скриншоты

<p align="center">
  <img src="docs/screenshots/v0.2.0-ru.png" width="520" alt="Интерфейс Chromify на русском: режимы ресурсов, иконка Chrome и переключатели политик" />
</p>

### Установка

1. Скачайте `Chromify-macOS-AppleSilicon.dmg` из [последнего релиза](https://github.com/mrpixoff/Chromify/releases/latest), откройте его и перетащите **Chromify** в **Applications**.
2. Снимите карантин с ad-hoc сборки:

   ```bash
   xattr -cr /Applications/Chromify.app
   ```

3. Запустите Chromify. macOS всё равно может попросить подтвердить первый запуск.

Приложение не нотаризовано. Сборка подписана ad hoc (`codesign -s -`), поэтому Gatekeeper не считает её приложением из Mac App Store.

### Ограничения

- **Только Apple Silicon.** Опубликованный DMG — сборка `arm64`; Intel и universal-бинарника нет.
- **Политикам ресурсов нужен перезапуск.** Подсказки планировщику (`taskpolicy`) применяются к запущенным рендерам сразу, но политики из `com.google.Chrome` Chrome читает при запуске. «Выкл» и «Макс» переводят рендеры на P-ядра, «Эко» — на E-ядра. **«Сбросить всё»** возвращает режим в «Выкл».
- **«Управляется вашей организацией».** Из-за локальных политик в `com.google.Chrome` Chrome показывает эту плашку. Так бывает с любой локальной политикой: сервера и удалённого управления здесь нет, а после **«Сбросить всё»** плашка исчезает.
- **Разрешения сайтов.** Для отзыва и сброса разрешений Chrome должен быть закрыт. Chromify удаляет только сохранённые разрешения (`Allow`) для уведомлений, геолокации, микрофона и камеры; явные запреты и другие типы разрешений остаются.
- **Фоновые агенты Google.** Отключение переименовывает подходящие plist-файлы `com.google.keystone.*` и `com.google.GoogleUpdater.*` и выгружает их из `launchd`. ПО Google может позже переустановить или снова включить свой апдейтер; «Сбросить всё» возвращает все отключённые plist-файлы.
- **Права на иконку.** Замена иконки Chrome зависит от macOS App Management. Обычная запись может быть заблокирована; тогда Chromify предлагает ручной вариант через Finder. Перед сменой или возвратом иконки полностью закройте Chrome через **Cmd + Q**.
- **Chrome Sync.** Необязательный переключатель «Не давать Sync перезаписывать настройки» исключает только тип данных «Настройки». Он не отключает Sync: закладки, пароли и вкладки синхронизируются дальше. `SyncDisabled` Chromify не выставляет.
- **Фоновая проверка.** Опциональный LaunchAgent выключен по умолчанию, запускается раз в шесть часов по фиксированному пути `/Applications/Chromify.app` и ещё не проверен на длинной дистанции.
- **Chrome должен быть закрыт для записи.** Применение и сброс ключей, очистка кэша и изменение разрешений сайтов блокируются при запущенном Chrome. Восстановление в один клик мягко закрывает Chrome, ждёт до 10 секунд и никогда не посылает `SIGKILL`; если Chrome не закрылся, база остаётся нетронутой.
- **Профили.** Селект появляется, когда в Chrome больше одного профиля. Изменения применяются к выбранному профилю; список профилей и отображаемые имена Chromify по-прежнему читает из `Local State`.
- **Версии Chrome различаются.** Набор политик проверен на Chrome 159. Google может добавлять, переименовывать и убирать политики в других версиях.
- **Без сети.** Chromify не делает сетевых запросов, не собирает аналитику и телеметрию.

### Сборка из исходников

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
| `CHROMIFY_CHROME_ROOT` | Корень данных Chrome для тестов политик, бэнгов и разрешений |
| `CHROMIFY_CONFIG_DIR` | Отдельная папка конфигурации Chromify |
| `CHROMIFY_LAUNCH_AGENTS_DIR` | Альтернативная папка LaunchAgents для тестов агентов Google |
| `CHROMIFY_CHROME_APP` | Bundle для живого теста иконки |
| `CHROMIFY_LIVE_ROOT` | Копия профиля для живого теста кэша |
| `CHROMIFY_NO_ADMIN` | Пропускает запрос прав администратора в тестах иконки |

### Откат

Нажмите **«Сбросить всё»** в Chromify. Приложение удалит все добавленные им ключи политик, вернёт режим ресурсов в «Выкл», удалит только свои строки поисковых ключей, снова включит отключённых агентов Google, выгрузит и удалит LaunchAgent и вернёт родную иконку Chrome.

Перед первым изменением политик Chromify сохраняет резервную копию в `~/.config/chromify/backup.plist`; перед правкой ключей, разрешений и иконки — `Web Data.bak`, `Preferences.bak` для каждого профиля в `~/.config/chromify/backups/<профиль>/` и копии иконки. Чтобы удалить приложение полностью, нажмите «Сбросить всё», закройте Chromify, удалите `/Applications/Chromify.app` и при желании `~/.config/chromify`.

### Структура проекта

```
src/                          фронтенд на TypeScript и словари EN/RU
src-tauri/src/backup.rs       бэкапы по профилям, SQLite-снапшоты и восстановление
src-tauri/src/icon.rs         отрисовка сквиркла, установка и возврат иконки
src-tauri/src/policies.rs     политики, режимы ресурсов, бекап и сброс
src-tauri/src/chrome.rs       статус, перезапуск, планировщик рендеров, эфемерное окно
src-tauri/src/bangs.rs        встроенные и свои ключи, редактор, JSON, запись в SQLite
src-tauri/src/profile.rs      список профилей и выбор активного
src-tauri/src/cache.rs        сканирование профилей и очистка кэша
src-tauri/src/permissions.rs  аудит и отзыв разрешений сайтов
src-tauri/src/google_agents.rs статус и переключатель LaunchAgent-агентов Google
src-tauri/src/state.rs        локальный снимок, режим ресурсов и состояние проверки
src-tauri/src/sync_agent.rs   опциональный LaunchAgent и --check-sync
docs/PROGRESS.md              журнал разработки
```

Chromify — независимая локальная утилита, не связанная с Google.

### Лицензия

MIT. См. [LICENSE](LICENSE).
