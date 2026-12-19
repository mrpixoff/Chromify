# Chromify — журнал прогресса

> Правило проекта: перед продолжением работы после паузы сначала прочитать этот файл.

## Текущий статус

**Этап 11 завершён: исправлены критические риски сохранности данных, выпущен обновлённый билд v0.2.0.**

- Продукт: нативная macOS-утилита Chromify на Tauri 2 + чистый TypeScript/HTML/CSS.
- Архитектура: без фоновых демонов, без Menu Bar extra; окно запускается по требованию.
- Приложение: `/Users/aayulin/Chromify`.
- Git: локальный репозиторий инициализирован; релиз `v0.2.0` опубликован на GitHub.

## Этап 1 — каркас, Liquid Glass, управление Chrome

### Сделано

- Создан Tauri 2 проект `Chromify` для Apple Silicon.
- Настроено прозрачное окно macOS с нативным `NSVisualEffectView`:
  - `transparent: true`, `decorations: true`, overlay title bar;
  - window effect `underWindowBackground`, dark appearance;
  - скрытый заголовок, кастомные traffic lights, drag region.
- Собран строгий нативный интерфейс в духе macOS Settings / Liquid Glass:
  - компактная шапка 48px: иконка, имя, живой статус Chrome, переключатель EN/RU;
  - две настоящие стеклянные карточки с hairline-разделителями;
  - системный SF Pro, системный синий `#0a84ff` только для главного действия;
  - убран весь лендинг: hero-заголовок, декоративная иконка Chrome, бейджи, roadmap, длинные описания;
  - окно `840×310`, минимум `720×300`, без пустого вертикального пространства;
  - плавные микро-анимации 120–150 мс и поддержка `prefers-reduced-motion`.
- Реализована локализация EN/RU:
  - полные словари без пустых строк;
  - автоопределение `AppleLocale` macOS через Rust-команду `system_locale`;
  - мгновенный переключатель EN/RU в шапке;
  - сохранение выбора в `localStorage` (`chromify.language`);
  - человекочитаемые названия локали, например «Русский (Россия)» / «Russian (Russia)».
- Реализован контроль Chrome:
  - индикатор статуса «Chrome запущен / закрыт / проверка» в шапке;
  - Rust-детектор только главного процесса Chrome (без Helper-процессов);
  - отображение установленной версии Chrome и времени последней проверки;
  - кнопка «Перезапустить Chrome» (мягкое завершение + повторный запуск);
  - кнопка «Тестовый профиль» с `--user-data-dir=/tmp/chromify-test-profile`;
  - ручное обновление статуса и лёгкий polling раз в 5 секунд только при открытом окне.
- Выход из приложения оставлен нативным (`Cmd+Q`); лишняя кнопка и Rust-команда `quit_app` удалены.
- Подготовлена архитектура под следующие модули: отдельные Rust-модули (`chrome`, `locale`), отдельный frontend API-слой и словари.

### Ключевые файлы

- `package.json`, `package-lock.json`, `tsconfig.json`, `index.html`
- `src/main.ts` — сборка UI и состояние приложения
- `src/styles.css` — компактный Liquid Glass в стиле macOS Settings
- `src/i18n/dictionaries.ts` — EN/RU словари
- `src/i18n/index.ts` — детектор локали и переводчик
- `src/i18n/locale-name.ts` — человекочитаемые названия локалей
- `src/lib/api.ts` — типизированный мост к Tauri
- `src-tauri/Cargo.toml`, `src-tauri/build.rs`
- `src-tauri/src/main.rs`, `src-tauri/src/lib.rs`
- `src-tauri/src/chrome.rs` — статус, перезапуск, тестовый профиль
- `src-tauri/src/locale.rs` — определение локали macOS
- `src-tauri/tauri.conf.json` — прозрачное окно, размеры и window effects
- `src-tauri/capabilities/default.json`
- `src-tauri/icons/*` — сгенерированный squircle app icon
- `scripts/generate-icon.py` — воспроизводимая генерация иконки
- `tests/i18n.test.mjs` — unit-тесты локализации
- `.unslop-anything/chart.md` — постоянный контекст ревью
- `.unslop-anything/visits/2026-12-09-2154-chromify-settings.md` — отчёт редизайна
- `docs/screenshots/stage-1.png` — актуальный скриншот (RU)
- `docs/screenshots/stage-1-settings.png` — RU
- `docs/screenshots/stage-1-settings-en.png` — EN
- `docs/screenshots/stage-1-before.png` — старый лендинг для сравнения

### Технические решения

- Вместо тяжёлого bundler используется `tsc` + нативная ESM-загрузка. Это уменьшает размер фронтенда и зависимостей, не влияя на архитектуру Tauri.
- Мост к Rust реализован через стабильный `window.__TAURI_INTERNALS__.invoke`, без лишнего JS-пакета.
- Детектор Chrome использует `ps -axo comm=` и сравнивает только путь главного исполняемого файла, поэтому Helper/Renderer/GPU-процессы не создают ложный статус.
- Перезапуск Chrome сделан через `killall -TERM` с ожиданием до 8 секунд, затем `open -a "Google Chrome"`.
- Локаль читается через `defaults read -g AppleLocale`; предусмотрен fallback на `LANG` и `en_US`.

### Проверки

- `npm test` — **15 passed, 0 failed**.
  - локали `ru_RU`, `ru-RU`, `en_US`, `fr_FR`, пустая строка, `null`;
  - fallback на английский;
  - совпадение ключей EN/RU;
  - отсутствие пустых переводов;
  - интерполяция плейсхолдеров;
  - форматирование локали в читаемое имя.
- `cargo test` — **6 passed, 0 failed**.
  - детектор главного процесса Chrome;
  - игнорирование Helper-процессов;
  - контракт JSON `{ running, version }`;
  - очистка локали от кавычек и `.UTF-8`.
- `npx tauri build --debug --no-bundle` — успешная сборка.
- Живое окно проверено: Chrome определён как запущенный, версия `158.0.8127.108`.
- Переключение EN/RU проверено на живом окне; выбор сохраняется.
- Автоопределение языка проверено: macOS `ru_RU` → интерфейс автоматически открылся на русском.
- Детектор `/unslop-anything`: остались только принятые `glass-everywhere` и `status-dot`.

### Известные ограничения этапа

- Реализован только Этап 1; модули А/Б/В/Г из исходного плана ещё не сделаны.
- Прямой запуск «Перезапустить Chrome» намеренно не выполнялся во время разработки, чтобы не закрыть пользовательские вкладки. Логика покрыта unit-тестом детектора; интеграционная проверка будет на тестовом профиле.
- Светлая тема не реализована: приложение намеренно тёмное.
- VoiceOver и полная клавиатурная навигация не проверялись; производительность не профилировалась.
- Иконка приложения сгенерирована локально и пока не подписана.

## Этап 2 — смена иконки Google Chrome (Модуль А)

### Сделано

- Убрана правая карточка «Общие» (версия/локаль/фоновый процесс); осталась одна карточка Chrome и карточка иконки.
- Окно сужено до компактного `520×620` (минимум `500×590`); кнопка «Перезапустить Chrome» перенесена в шапку.
- Реализована карточка «Иконка Chrome»:
  - Drag & Drop и нативный выбор файла (`.png`, `.jpg`, `.jpeg`, `.webp`, `.icns`), лимит 30 МБ;
  - встроенный минималистичный пресет `chrome-minimal.png` (генерируется скриптом);
  - живой мини-Dock (Finder, Safari, Chrome) с настоящими иконками системы;
  - предпросмотр выбранной иконки в зоне загрузки;
  - кнопки «Применить иконку» и «Вернуть родную» с состояниями загрузки.
- Rust-генератор squircle (`src-tauri/src/icon.rs`):
  - вписывание по `contain` в контент-бокс 80% от 1024 px с прозрачным полем ~10%;
  - суперэллипс (показатель 5.0) с 4×4 суперсэмплингом сглаженных краёв;
  - поддержка `.icns` через `sips`, чтение PNG/JPEG/WebP через крейт `image`.
- Установка/возврат иконки:
  - `NSWorkspace::setIcon_forFile_options` на `/Applications/Google Chrome.app` (без правки подписи браузера);
  - `killall Dock` для мгновенного обновления;
  - возврат через `setIcon(nil)` — точная родная иконка из bundle, с fallback на PNG-бекап;
  - бекап `backup-icon.icns` + `backup-icon.png`, сохранение применённой иконки `applied-icon.png`, предпросмотр `preview.png` в `~/.config/chromify/`.
- Поддержка тестового app-пути через `CHROMIFY_CHROME_APP`, чтобы проверять установку/возврат иконки на временном `.app`, не трогая настоящий Chrome.

### Ключевые файлы

- `src-tauri/src/icon.rs` — squircle-рендер, статус, применение/возврат иконки, мини-Dock.
- `src-tauri/src/lib.rs` — регистрация команд `preview_icon`, `preview_preset_icon`, `icon_status`, `dock_icons`, `apply_icon`, `restore_icon`.
- `src/main.ts`, `src/styles.css` — карточка иконки, mini-Dock, drag&drop, состояния.
- `src/lib/api.ts` — типы `IconPreview`, `IconStatus`, `DockIcons` и вызовы.
- `src/i18n/dictionaries.ts` — EN/RU строки модуля иконки.
- `public/presets/chrome-minimal.png` — встроенный пресет.
- `scripts/generate-preset-icon.py` — воспроизводимая генерация пресета.
- `docs/screenshots/stage-2.png` — превью иконки в рабочем окне (RU).

### Проверки

- `npm test` — **15 passed, 0 failed**.
- `cargo test` — **10 passed, 0 failed** (добавлены тесты squircle):
  - центр сохраняется, углы прозрачны;
  - прозрачное поле по периметру;
  - широкое изображение не выходит за контент-бокс;
  - round-trip сохранения/чтения PNG 1024×1024.
- `npx tauri build --debug --no-bundle` — успешная сборка.
- Автоопределение языка проверено на чистом профиле WebKit: macOS `ru_RU` → интерфейс открылся на русском (RU активен).
- Сквозная проверка иконки на временном `.app` (`/tmp/ChromifyIconTest.app`): применение пресета → иконка файла совпала с `preview.png` (средняя разница ≈ 0); возврат → `.app` вернулся к родной иконке, `applied-icon.png` удалён.
- Убрана дублирующаяся иконка из зоны Drag & Drop: при отсутствии выбора показывается только подсказка, иконка появляется лишь для выбранного/активного кастомного варианта.

### Известные ограничения этапа

- Реальный Chrome не переиконен во время разработки: проверка установки/возврата шла на временном `.app`, чтобы не менять внешний вид браузера без запроса.
- Иконка применяется к `.app` в `/Applications`; если Chrome установлен в другом месте, путь берётся из `CHROMIFY_CHROME_APP` (по умолчанию `/Applications/Google Chrome.app`).
- Светлая тема по-прежнему вне рамок.

## Этап 3 — твики Chrome, очистка кэша, бекап (Модули Б, В)

### Сделано

- Rust-модуль политик `src-tauri/src/policies.rs`:
  - 8 независимых твиков, каждый сопоставлен реальным политикам `com.google.Chrome`;
  - интерфейс: Google Lens (2 ключа), боковая панель/AI-оверлеи, карточки Новой вкладки, запросы сохранения паролей/адресов;
  - приватность: фоновая работа, телеметрия/сбои, принудительный вход, проверки обновлений Keystone;
  - чтение через `defaults export com.google.Chrome -` (plist), запись/удаление через `defaults write/delete`;
  - авто-бекап `~/.config/chromify/backup.plist` перед первым изменением;
  - откат `reset_policies` восстанавливает значения из бекапа, а отсутствовавшие ключи удаляет — точный возврат к состоянию до Chromify.
- Rust-модуль кэша `src-tauri/src/cache.rs`:
  - сканирует `~/Library/Application Support/Google/Chrome/Default` и `Profile *`;
  - категории `cache` (Cache, Code Cache, GPUCache) и `serviceWorker` (CacheStorage, ScriptCache);
  - рекурсивный подсчёт размеров, безопасная очистка только выбранных категорий;
  - при запущенном Chrome возвращает ошибку и не удаляет ничего;
  - никогда не трогает Login Data, Cookies, Bookmarks, History, Extensions.
- Интерфейс:
  - карточки «Интерфейс и элементы браузера» и «Приватность, скорость и батарея» с нативными тумблерами (все выключены по умолчанию);
  - карточка «Очистка кэша» с реальными размерами, чекбоксами, подсказкой и предупреждением при запущенном Chrome;
  - карточка «Сброс» с кнопкой «Сбросить всё» (политики + родная иконка);
  - окно `520×780` (минимум `500×620`) с прокруткой контента.
- Команды Tauri: `policies_status`, `set_policy`, `reset_policies`, `cache_status`, `clean_cache`, `reset_all`.

### Ключевые файлы

- `src-tauri/src/policies.rs` — политики, бекап, откат.
- `src-tauri/src/cache.rs` — скан и безопасная очистка кэша.
- `src-tauri/src/lib.rs` — регистрация команд и `reset_all`.
- `src/lib/api.ts` — типы и вызовы политик/кэша/сброса.
- `src/main.ts`, `src/styles.css` — тумблеры, карточки кэша и сброса.
- `src/i18n/dictionaries.ts` — EN/RU строки этапа.
- `docs/screenshots/stage-3.png` — твики, размеры кэша и сброс (RU).

### Проверки

- `npm test` — **15 passed, 0 failed**.
- `cargo test` — **21 passed, 0 failed** (добавлено 11 тестов):
  - определение состояния твика по всем ключам;
  - применение/откат твика в словаре;
  - откат из бекапа восстанавливает старые значения и удаляет новые ключи;
  - round-trip plist-бекапа через файл;
  - уникальность id твиков;
  - подсчёт размеров по категориям и профилям;
  - очистка только выбранных категорий с сохранением Login Data/Cookies/Bookmarks/History/Extensions;
  - нулевой размер после полной очистки;
  - no-op для неизвестной категории;
  - защита от попадания приватных путей в список очистки.
- `npx tauri build --debug --no-bundle` — успешная сборка.
- Живая проверка на реальном домене: включение Google Lens записало `GoogleLensDesktopEnabled=0`, `LensOverlaySettings=1`, создало `backup.plist`; кнопка «Сбросить всё» удалила оба ключа, и `defaults export` после сброса **побайтово совпал** с исходным снимком домена (`diff` пуст). Функции сброса иконки вызваны best-effort.
- Скриншот `stage-3.png` показывает реальные размеры (кэш 5.6 MB, Service Worker 4.96 GB) и предупреждение о запущенном Chrome.

### Известные ограничения этапа

- Очистка кэша вживую не запускалась (Chrome был открыт), чтобы не удалять данные без явного запроса; логика покрыта тестами на временной папке.
- Политики применяются к `com.google.Chrome` в пользовательском домене; для вступления в силу нужен перезапуск Chrome (в интерфейсе есть подсказка).
- Светлая тема по-прежнему вне рамок.

## Этап 4 — отказ от расширений, ИИ-политики и !бэнги

### Решение об отказе от Новой вкладки

Chrome 158 stable перестал принимать `--load-extension` («--load-extension is not allowed in Google Chrome, ignoring.»), поэтому установка локального расширения Новой вкладки через Chromify стала нерабочей. Генератор `newtab.rs`, его команды, карточка, API, стили, словари и `~/.config/chromify/newtab-ext/` удалены; `reset_all` больше не трогает расширения. Родная Новая вкладка Chrome остаётся нетронутой.

### Сделано

- Карточка **«ИИ в Chrome»** (`category: "ai"`):
  - 8 независимых политик: `AIModeSettings=1`, `GeminiSettings=1`, `GenAILocalFoundationalModelSettings=1`, `HelpMeWriteSettings=2`, `HistorySearchSettings=2`, `TabCompareSettings=2`, `CreateThemesSettings=2`, `DevToolsGenAiSettings=2`;
  - все выключены по умолчанию, каждая с подсказкой `?` EN/RU;
  - общий `GenAiDefaultSettings` намеренно не выставляется — тест это проверяет;
  - ИИ убран из общей карточки интерфейса, `SideSearchEnabled` переформулирован без упоминания ИИ.
- Rust-модуль `src-tauri/src/bangs.rs`:
  - 40 встроенных ключей (`!g`, `!ya`, `!ddg`, `!b`, `!br`, `!px`, `!gpt`, `!cl`, `!gm`, `!ds`, `!yt`, `!ytm`, `!tw`, `!vk`, `!kp`, `!imdb`, `!sp`, `!ym`, `!gh`, `!gl`, `!so`, `!mdn`, `!rs`, `!cr`, `!npm`, `!pypi`, `!arch`, `!hn`, `!hf`, `!w`, `!wen`, `!tr`, `!gtr`, `!dl`, `!r`, `!hb`, `!ymap`, `!gmap`, `!oz`, `!wb`);
  - свои поисковики в `~/.config/chromify/bangs-custom.json` (короткое имя, название, URL с `{searchTerms}`);
  - статус, добавление, применение и сброс; запись в SQLite-таблицу `keywords` профиля `Default` через системный `/usr/bin/sqlite3`;
  - при запущенном Chrome запись блокируется (кроме изолированного `CHROMIFY_CHROME_ROOT`);
  - авто-бекап `Web Data` в `~/.config/chromify/Web Data.bak`;
  - строки Chromify помечаются `sync_guid='chromify:<keyword>'` и учитываются в `bangs-managed.json`; существующие пользовательские ключи не перезаписываются и не присваиваются;
  - `reset_all` вызывает `bangs_reset` и удаляет только строки Chromify.
- Интерфейс:
  - карточка «Поисковики и !бэнги» с фильтром, чекбоксами в две колонки, формой «+ Добавить свой» и кнопками применения/сброса;
  - счётчик выбранных, подсказка о Tab/пробеле и предупреждение при запущенном Chrome;
  - окно осталось `520×780`;
  - добавлены EN/RU строки для всех новых элементов и `data-i18n-placeholder`.
- Релиз: `Chromify.app` собран, подписан ad hoc (`codesign -s -`, потому что identity `Chromify Local Sign` на машине нет), установлен в `/Applications`; собран `Chromify-macOS-AppleSilicon.dmg`.

### Ключевые файлы

- `src-tauri/src/bangs.rs` — встроенные/свои ключи, SQL, манифест, live-тест.
- `src-tauri/src/policies.rs` — 8 ИИ-политик и live-тесты.
- `src-tauri/src/lib.rs` — команды бэнгов, `bangs_cleared` в `reset_all`, live-тест сброса.
- `src-tauri/src/cache.rs` — live-тест очистки на копии профиля.
- `src-tauri/src/icon.rs` — `CHROMIFY_CONFIG_DIR`, live-тест иконки.
- `src/main.ts`, `src/lib/api.ts`, `src/styles.css` — карточки ИИ и бэнгов.
- `src/i18n/dictionaries.ts` — EN/RU строки этапа.
- `docs/screenshots/stage-4-en.png`, `docs/screenshots/stage-4-ru.png` — обе карточки (композит из двух состояний окна).
- `README.md` — двуязычное описание, сборка, тестовые переменные.
- `Chromify-macOS-AppleSilicon.dmg`.

### Проверки

- `npm test` — **15 passed, 0 failed**.
- `cargo test` — **30 passed, 0 failed, 7 ignored** (добавлены тесты бэнгов, ИИ-политик и live-сценарии).
- **Иконка** (`/tmp/ChromifyIconTest.app`, `CHROMIFY_CONFIG_DIR=/tmp/chromify-icon-config`):
  - `apply: custom_active=true can_restore=true`, ресурс `Icon\r` появился, `app.icns` не изменился (SHA-1 `c4eefc6e…`);
  - `restore: custom_active=false`, `Icon\r` удалён, SHA-1 `app.icns` тот же.
- **Политики**:
  - `live_roundtrip_all_tweaks` → `applied 20 tweaks`, затем `restored baseline for all tweaks`;
  - `live_apply_ai_subset` записал `AIModeSettings=1`, `GeminiSettings=1`, `HelpMeWriteSettings=2`; остальные ИИ-ключи и `GenAiDefaultSettings` отсутствуют (`defaults read` → not set);
  - в изолированном профиле `chrome://policy` показывает эти три политики со значениями, а `GenAILocalFoundationalModelSettings`, `HistorySearchSettings`, `TabCompareSettings`, `CreateThemesSettings`, `DevToolsGenAiSettings` и `GenAiDefaultSettings` — «Не задано».
- **Кэш** (копия профиля `/tmp/chromify-test-profile`):
  - до: `cache=727141`, `serviceWorker=561825` байт;
  - после: `cache=0`, `serviceWorker=0`;
  - SHA-1 `Cookies` и `Bookmarks` до/после совпали (`c23aafc2…`, `8b340172…`); History/Bookmarks/Cookies на месте.
- **!бэнги** (копия `Web Data`, 42 исходных ключа):
  - `live_bangs_roundtrip`: после применения добавлены `!yt` и `!gh` (managed 2), после сброса удалены (managed 0), все 42 исходных ключа целы;
  - `live_reset_all_clears_bangs`: до `!yt`; после `reset_all` — `!yt` нет, `google.com` остался, 3 ИИ-политики сняты.
- **Скриншоты**: `stage-4-en.png` и `stage-4-ru.png` сняты с живого окна, показывают карточку ИИ и карточку поисковиков с формой добавления.
- **Релиз**: `npx tauri build` → `Chromify.app` (4.3 MiB) и DMG (2.6 MiB); `codesign --verify --deep --strict` → OK, `Signature=adhoc`; DMG SHA-256 `2a207a4f…`.

### Известные ограничения этапа

- Запись `keywords` в живой профиль не выполнялась при запущенном Chrome: проверка шла на полной копии `Web Data`, как и требует блокировка.
- Бэнги применяются только к профилю `Default`.
- Возможности Chrome ограничены его политиками: отключение функции в интерфейсе не блокирует сайт `google.com` или `gemini.google.com`.
- Сборка подписана ad hoc; нотаризация не выполнялась.
- Светлая тема по-прежнему вне рамок.

## Этап 5 — упрощение интерфейса, активный профиль, схема Chrome 158 и надёжная иконка

### Решение об упрощении

Из продукта убраны четыре пункта, которые дублировали системные настройки или требовали отдельного сопровождения: `manifestV2` (`ExtensionManifestV2Availability`), `keystone`, `browserSignin` и `passwordPrompts` (`PasswordManagerEnabled` + `AutofillAddressEnabled`). Все 8 ИИ-политик оставлены без изменений, общий `GenAiDefaultSettings` по-прежнему не выставляется. Дубль подсказки «Перезапустите Chrome…» удалён — осталась одна строка на карточке ИИ. Плейсхолдер своего бэнга изменён с `abc` на `!abc`.

### Сделано

- `src-tauri/src/policies.rs`: удалены четыре твика и их ключи; добавлен регрессионный тест `removed_tweaks_and_policies_are_gone`, который проверяет отсутствие и id, и политик.
- `src/main.ts`: массивы `PRIVACY_TWEAKS` и `BROWSER_TWEAKS` сокращены; удалена вторая подсказка о перезапуске; плейсхолдер берётся из словаря.
- `src/i18n/dictionaries.ts`: удалены EN/RU строки четырёх пунктов, добавлены `cache.activeProfile`, `bangs.activeProfile`, `icon.fallback`, `icon.fallbackDone`; `bangs.shortPlaceholder` = `!abc`.
- Новый модуль `src-tauri/src/profile.rs`:
  - читает `Local State` и определяет активный профиль по `profile.last_used`, затем первому из `profile.last_active_profiles`, затем по `profile.info_cache`;
  - возвращает каталог (`Default`, `Profile 1`, …) и отображаемое имя;
  - при отсутствии файла или неизвестном профиле безопасно откатывается к `Default`;
  - три unit-теста на приоритеты и фолбэк.
- `bangs.rs`:
  - запись идёт в активный профиль, а не в `Default`;
  - вставка строки соответствует схеме Chrome 158: `keyword`, `short_name`, `url`, `safe_for_autoreplace=0`, `is_active=1`, `sync_guid` — UUID v4, `originating_url='chromify://bang'`;
  - `date_created`/`last_modified` пишутся как Windows FILETIME (`(unix + 11644473600) * 10_000_000`);
  - обновление существующей строки Chromify и удаление при сбросе используют тот же маркер;
  - добавлен тест схемы и live-тест `live_apply_bangs_for_inspection`, оставляющий `!yt` в копии профиля.
- `cache.rs` и `lib.rs`: `CacheStatus`/`BangsStatus` содержат `profileName`; интерфейс показывает «Активный профиль: …» на карточках кэша и бэнгов.
- `icon.rs`:
  - установка пишет `Icon\r` в bundle и ставит флаг Finder `C`; возврат удаляет `Icon\r` и снимает флаг;
  - при отказе обычной записи вызывается временный shell-скрипт через `osascript … with administrator privileges` (`cp` + `/usr/bin/SetFile -a C`, при возврате `rm -f` + `SetFile -a c`);
  - отказ диагностируется точно: проверяются владелец/права и пробная запись, чтобы отличить Unix-права от macOS App Management (TCC), которая блокирует запись даже root;
  - запасной вариант `icon_fallback` копирует PNG на Рабочий стол, кладёт его в буфер обмена как `«class PNGf»` и открывает окно «Информация» Finder; кнопка показывается только при отказе/отмене;
  - `sips -s format icns` на текущей macOS отказывается писать ICNS (`Error 13`), поэтому контейнер `.icns` собирается в Rust из PNG-чанков `icp4…ic10`; конвертация обратно через `sips -s format png` подтверждена тестом;
  - добавлены live-тесты диагностики реального Chrome, запасного варианта и админ-roundtrip; `CHROMIFY_NO_ADMIN` отключает запрос прав в автоматических прогонах.
- `src/lib/api.ts`, `src/main.ts`, `src/styles.css`: типы `profileName`/`IconFallback`, кнопка запасного варианта на всю ширину карточки, состояние `iconFallbackVisible`.
- `src-tauri/tauri.conf.json`: `signingIdentity` = `-`, потому что identity `Chromify Local Sign` на машине отсутствует.
- README и этот журнал обновлены; релиз пересобран.

### Ключевые файлы

- `src-tauri/src/profile.rs` — определение активного профиля и его имени.
- `src-tauri/src/bangs.rs` — схема Chrome 158, UUID, FILETIME, активный профиль.
- `src-tauri/src/icon.rs` — админ-путь, диагностика App Management, ICNS-энкодер, запасной вариант.
- `src-tauri/src/policies.rs` — сокращённый список твиков и регрессионный тест.
- `src-tauri/src/cache.rs`, `src-tauri/src/lib.rs` — `profileName` и команда `icon_fallback`.
- `src/main.ts`, `src/lib/api.ts`, `src/i18n/dictionaries.ts`, `src/styles.css` — профиль, запасная кнопка, `!abc`.
- `src-tauri/tauri.conf.json` — ad-hoc подпись.

### Проверки

- `npm test` — **15 passed, 0 failed**.
- `cargo test` — **36 passed, 0 failed, 11 ignored**.
- **Бэнги, схема Chrome 158** (копия активного профиля `/tmp/chromify-live-profile`):
  - `live_apply_bangs_for_inspection` → `applied !yt to profile "Mr.Пых"; managed=1`;
  - в SQLite: `short_name=YouTube`, `keyword=!yt`, `url=https://www.youtube.com/results?search_query={searchTerms}`, `originating_url=chromify://bang`, `safe_for_autoreplace=0`, `is_active=1`, `sync_guid=6f0d5ef7-413b-432c-8e5a-f33730612c90`, `date_created=last_modified=134415407050000000`.
- **Живая проверка `!yt`**: Chrome запущен с `--user-data-dir=/tmp/chromify-live-profile --remote-debugging-port=9223`; через CDP в `chrome://settings/searchEngines` найдены узлы `YouTube`, `!yt`, `https://www.youtube.com/results?search_query=%s`. Скриншот — `/tmp/chromify-search-engines.png`.
- **Иконка, реальный Chrome**:
  - NSWorkspace возвращает `false`; привилегированный `cp` возвращает `cp: /Applications/Google Chrome.app/Icon\r: Operation not permitted (1)`;
  - владелец/права `aayulin:admin drwxrwxr-x`, Unix-права разрешают запись — причина именно App Management (TCC);
  - `app.icns` SHA-1 до и после `c4eefc6e45b6dbde4f5c8197cf44d8d6b625ab64`, файл `Icon\r` не создан;
  - `restore_icon` после неудачного apply вернул `custom_active=false can_restore=true`, ничего не удалив.
- **Иконка, временное приложение** `/tmp/ChromifyIconTest.app`:
  - apply → `custom_active=true`, `Icon\r` появился, `app.icns` не изменился;
  - restore → `custom_active=false`, `Icon\r` удалён.
- **Запасной вариант**: `live_real_chrome_fallback` создал `~/Desktop/Chromify Chrome Icon.png`, буфер обмена содержит `«class PNGf», 27662`, окно «Информация» Finder открылось (повторный запуск создал `… 2.png`).
- **Интерфейс**: карточка приватности показывает только 3 пункта, в интерфейсе нет переключателя паролей, карточка ИИ цела; кэш и бэнги показывают «Активный профиль: Mr.Пых»; плейсхолдер — `!abc`.
- **Релиз**: `npx tauri build` → `/Applications/Chromify.app` (4,5 MB, `Signature=adhoc`, `codesign --verify --deep --strict` OK) и `Chromify-macOS-AppleSilicon.dmg` (2,7 MB); DMG SHA-256 `40bebd19b1d9e18f595bd855c27d8640983266b5f18160106a958ea3c20580a8`.

### Известные ограничения этапа

- На этой машине macOS App Management запрещает запись в `/Applications/Google Chrome.app` даже с правами администратора (`Operation not permitted`), поэтому установка иконки на реальный Chrome не завершается без ручного разрешения в «Системные настройки → Конфиденциальность и безопасность → Управление приложениями». До этого работает запасной вариант с `Cmd + I`.
- `sips` больше не пишет `.icns`; контейнер собирается в Rust, совместимость проверена обратной конвертацией через `sips`.
- Бэнги по-прежнему применяются только при закрытом Chrome; запись в живой профиль не выполнялась.
- Сборка подписана ad hoc; нотаризация не выполнялась.
- Светлая тема по-прежнему вне рамок.

## Этап 6 — полировка перед публикацией

### Решение

В Chrome 158 три политики не давали заметного эффекта в интерфейсе, поэтому удалены: `NTPCardsVisible`, `SideSearchEnabled` и `TabSearchEnabled`. В карточке «Интерфейс и элементы браузера» остались Google Lens и отключение промо. Заодно добавлено короткое пояснение про плашку «Управляется вашей организацией»: это стандартная реакция Chrome на локальные ключи `com.google.Chrome.plist`, без сервера и удалённого доступа, и она полностью убирается кнопкой «Сбросить всё».

### Сделано

- `src-tauri/src/policies.rs`: удалены три `Tweak`; тест `removed_tweaks_and_policies_are_gone` расширен id и ключами `NTPCardsVisible`/`SideSearchEnabled`/`TabSearchEnabled`; тест отката переведён на `promotions`/`PromotionsEnabled`.
- `src/main.ts`: из `INTERFACE_TWEAKS` убраны `sideSearch`, `ntpCards`, `tabSearch`; в карточку «Сброс» добавлен футер с пояснением.
- `src/i18n/dictionaries.ts`: удалены EN/RU строки трёх пунктов; добавлен `reset.managedNote` на обоих языках.
- `README.md` (EN + RU): обновлён список возможностей интерфейса и добавлено пояснение про «Managed by your organization» / «Управляется вашей организацией» в разделе безопасности.
- Пересобраны `/Applications/Chromify.app` и `Chromify-macOS-AppleSilicon.dmg`.

### Проверки

- `npm test` — **15 passed, 0 failed**.
- `cargo test` — **36 passed, 0 failed, 11 ignored**.
- `npx tauri build` → `Chromify.app` (4,52 MiB) и DMG (2,71 MiB); `codesign --verify --deep --strict` → OK, `Signature=adhoc`.
- Живая проверка интерфейса: в карточке «Интерфейс и элементы браузера» остались только Google Lens и промо; в карточке «Сброс» виден текст про «Управляется вашей организацией».
- DMG SHA-256 — `b9424438a807788faa99060ec719efb1e05d01a9a8d444c9f01a0fd8f72f6458`.

### Известные ограничения этапа

- В интерфейсе остаются только Google Lens и промо из категории «Интерфейс»; остальные политики интерфейса Chrome 158 не поддерживает с заметным эффектом.
- Ограничение App Management для иконки реального Chrome и ad-hoc подпись сборки сохраняются с этапа 5.

## Этап 7 — перетаскивание окна, снимок бэнгов и восстановление

### Решение

Шапка окна стала drag-зоной (`data-tauri-drag-region="deep"`), при этом кнопки, статус Chrome и переключатель `EN | RU` явно исключены. Выбранные бэнги и включённые политики теперь сохраняются в `~/.config/chromify/profile-state.json`; любая сверка с `Web Data` идёт по временной копии с `-wal`/`-shm`, поэтому безопасна при открытом Chrome.

Добавлены два независимых сценария:

- восстановление в один клик — при открытии карточка показывает число пропавших бэнгов, кнопка мягко закрывает Chrome (`osascript`), ждёт до 10 секунд без `SIGKILL`, восстанавливает только пропавшие строки и запускает Chrome обратно, если он был открыт;
- опциональная фоновая проверка — LaunchAgent `com.chromify.sync-check` с `StartInterval = 21600` запускает `/Applications/Chromify.app/Contents/MacOS/chromify --check-sync`, не открывает окно, отправляет максимум одно уведомление на одинаковый набор пропавших ключей и выходит.

### Сделано

- `src-tauri/src/state.rs`: `SnapshotBang`/`Snapshot`/`SyncState`, пути в `~/.config/chromify`, загрузка/сохранение/раздельное обновление бэнгов и политик, очистка sync-состояния, сортированный fingerprint и антиспам `should_notify`; три unit-теста.
- `src-tauri/src/sync_agent.rs`: генерация plist (`Label`, `ProgramArguments`, `StartInterval`, `RunAtLoad=false`, `KeepAlive=false`), установка/выгрузка через `launchctl bootstrap`/`bootout`, уведомление macOS с EN/RU текстом по системной локали, `check_sync` и команды `sync_agent_status`/`set_sync_agent`; тесты plist и антиспама.
- `src-tauri/src/bangs.rs`: чтение `Web Data` через временную копию, `missing_at`/`missing_bangs`, поля `missingCount`/`missingKeywords` в статусе, восстановление пропавших строк `restore_rows_at`, сценарий `restore_missing_with_timeout` с инъекцией `is_running`/`quit`/`open`, команда `bangs_restore_missing`, запись снимка при apply и очистка при reset; тесты восстановления на копии, отмены по таймауту и подсчёта пропавших.
- `src-tauri/src/chrome.rs`: публичные `is_running`, `quit`, `open`, `wait_until_closed`; тесты успешного ожидания и таймаута.
- `src-tauri/src/policies.rs`: `PolicyValue::StrList`, запись массива через `defaults write -array`, твик `syncPreferences` (`SyncTypesListDisabled = ["preferences"]`, `SyncDisabled` не трогается), `enabled_ids` и сохранение снимка политик; тест списка.
- `src-tauri/src/lib.rs`: модули `state`/`sync_agent`, команды восстановления и агента, удаление агента в `reset_all`, CLI-ветка `check_sync_cli`.
- `src-tauri/src/main.rs`: `--check-sync` завершает работу до создания окна.
- `src-tauri/capabilities/default.json`: `core:window:allow-start-dragging`.
- `src/main.ts`, `src/lib/api.ts`, `src/i18n/dictionaries.ts`, `src/styles.css`: drag-шапка, баннер пропавших бэнгов, кнопка восстановления, тумблер фоновой проверки с подсказкой `?`, твик `syncPreferences`, EN/RU строки и стили.
- README (EN + RU) и этот журнал обновлены; релиз пересобран.

### Проверки

- `npm test` — **15 passed, 0 failed**.
- `cargo test` — **47 passed, 0 failed, 11 ignored**.
- `npx tauri build` → `Chromify.app` (4,55 MiB) и `Chromify_0.1.0_aarch64.dmg` (2,73 MiB); сборка подписана ad hoc.
- `/Applications/Chromify.app` обновлён, DMG скопирован в `Chromify-macOS-AppleSilicon.dmg`.
- `chromify --check-sync` с пустой временной конфигурацией завершился с кодом `0` без окна.
- DMG SHA-256 — `2c95fe56ddbe98f62f68fc3c1e4c7649dbc08964f4b67c7760d914efb9439796`.

### Известные ограничения этапа

- LaunchAgent запускает приложение по фиксированному пути `/Applications/Chromify.app/Contents/MacOS/chromify`; при переносе приложения тумблер нужно включить заново. Для тестов путь переопределяется `CHROMIFY_AGENT_PROGRAM`.
- Уведомление подавляется только для того же набора ключей; при новом наборе пропавших бэнгов оно придёт снова.
- Восстановление пишет в реальную `Web Data`, поэтому требует закрытого Chrome; при таймауте закрытия база не меняется.
- Ограничение App Management для иконки реального Chrome и ad-hoc подпись сборки сохраняются с этапа 5.

## Этап 8 — новая иконка, README и финальная сборка

### Решение

Иконкой стала готовая SVG-композиция пользователя: тёмный сквиркл, разноцветная шестерёнка и белый гаечный ключ. SVG отрендерен в PNG 1024×1024 через headless Chrome с прозрачным фоном, потому что `sips` искажает `feGaussianBlur`. Проверены альфа-канал по углам и цвета всех четырёх лепестков градиента.

README переписан в сдержанном стиле macOS-утилит: короткое описание, три компактных бейджа, свежие скриншоты EN/RU, список возможностей, установка из DMG с `xattr -cr`, честные ограничения, сборка из исходников и откат. Английская и русская части синхронизированы по смыслу; удалены пункты, которых нет в коде.

### Сделано

- `src-tauri/icons/icon.png` — новый PNG 1024×1024 с прозрачными углами; `npx tauri icon src-tauri/icons/icon.png` пересобрал `icon.icns`, `32x32`, `64x64`, `128x128`, `128x128@2x`.
- `public/chromify-icon.png` обновлён тем же изображением, чтобы новая иконка была и в шапке приложения.
- `README.md` (EN + RU) переписан: убраны канцелярит и кальки, синхронизированы обе языковые части, убраны дубли бейджей из русской части, добавлены установка, ограничения, сборка и откат.
- `LICENSE` — MIT в корне репозитория.
- `docs/screenshots/stage-8-en.png`, `docs/screenshots/stage-8-ru.png` — свежие скриншоты окна с новой иконкой, одинаковым состоянием Chrome и без фокуса на переключателе языка.
- `/Applications/Chromify.app` пересобран и подписан: `codesign --force --deep --sign -`.
- `Chromify-macOS-AppleSilicon.dmg` обновлён; `killall Dock` выполнен.

### Проверки

- `npm test` — **15 passed, 0 failed**.
- `cargo test` — **47 passed, 0 failed, 11 ignored**.
- PNG иконки: 1024×1024, `hasAlpha: yes`; углы `(0,0,0,0)`, лепестки шестерёнки сохранили красный `#EA4335`, синий `#4285F4`, зелёный `#34A853` и жёлтый `#FBBC05`.
- `codesign --verify --deep --strict /Applications/Chromify.app` — OK, `Signature=adhoc`.
- Скриншоты сняты с установленного приложения; EN и RU показывают одинаковый статус Chrome (запущен, версия 159.0.8154.59).
- DMG SHA-256 — `f018acec1e635a3e6624559357016fc09482640840784d985c290f01dc9cdce3`.

### Известные ограничения этапа

- DMG и файлы сборки намеренно не входят в коммит: в репозиторий попадают только исходники, иконки, README, LICENSE, скриншоты и журнал.
- Приложение по-прежнему только `arm64` и подписано ad hoc; нотаризации нет.
- Ограничение App Management для иконки реального Chrome и непроверенный на длинной дистанции LaunchAgent сохраняются.

## Этап 9 — Chromify v0.2.0, этап 1: приватность и контроль (бэкенд)

### Решение

Первый этап v0.2.0 выполнен только на уровне Rust-бэкенда и контрактов `src/lib/api.ts`. Интерфейс и сборка DMG намеренно не менялись: пользователь просил остановиться перед UI и дождаться команды «продолжай».

Новые политики сделаны независимыми тумблерами в существующей модели `TWEAKS`, поэтому они автоматически попадают в бэкап, сброс и `profile-state.json`. Разрешения сайтов читаются из `Preferences` выбранного профиля, а не из глобального состояния; изменения разрешены только при закрытом Chrome, перед записью создаётся `Preferences.bak`. Google-агенты отключаются обратимо: plist переименовывается в `.plist.disabled`, задача выгружается через `launchctl bootout`; `reset_all` загружает её обратно.

### Сделано

- `policies.rs`: добавлены `webrtcLeak` (`WebRtcIPHandling = disable_non_proxied_udp`), `blockNotifications` (`DefaultNotificationsSetting = 2`) и `blockGeolocation` (`DefaultGeolocationSetting = 2`).
- `google_agents.rs`: поиск `com.google.keystone.*` и `com.google.GoogleUpdater.*` в `~/Library/LaunchAgents`, безопасное отключение/включение, статус и откат в `reset_all`.
- `permissions.rs`: аудит `profile.exceptions` для уведомлений, геолокации, микрофона и камеры; список только `Allow = 1`, сортировка по домену; отзыв одного сайта, сброс выданных разрешений, `Preferences.bak`.
- `chrome.rs`: `launch_test_profile` заменён на `launch_ephemeral_window` — уникальная папка `/tmp/chromify-ephemeral-<timestamp>`, изолированный Chrome, удаление папки после закрытия окна в фоновом потоке.
- `profile.rs`: `profiles()` из `Local State` → `info_cache` плюс папки на диске, `select()` для выбранного профиля; команда `profiles_list`.
- `cache.rs`, `bangs.rs`, `permissions.rs`: команды принимают `profile_dir` и по умолчанию используют последний активный профиль.
- `bangs.rs`: редактирование ключа/названия/URL встроенных и своих бэнгов, удаление своих, синхронизация `profile-state.json`; экспорт и импорт JSON с проверкой формата, версии, URL и `{searchTerms}`.
- `lib.rs`: регистрация новых команд и поле `googleAgentsRestored` в результате сброса.
- `src/lib/api.ts`: типы и обёртки для профилей, разрешений, агентов, эфемерного окна и редактора бэнгов; старый `launchTestProfile` оставлен алиасом, чтобы не менять UI.
- `src/i18n/dictionaries.ts`: новые ключи EN + RU.

### Проверки

- `npm test` — **15 passed, 0 failed**.
- `cargo test` — **68 passed, 0 failed, 11 ignored**.
- Новые Rust-тесты покрывают значения политик, отключение/включение Google-агентов, парсинг и отзыв разрешений на копии `Preferences`, список профилей, редактирование/удаление/экспорт/импорт бэнгов и очистку эфемерной папки.

### Известные ограничения этапа

- UI, скриншоты, версия в манифестах и DMG не обновлялись — это следующие этапы.
- Редактирование бэнга пишет в `Web Data` только при закрытом Chrome; иначе меняется конфигурация и снимок, а строка Chrome обновится при следующем применении.
- При сбое `launchctl bootstrap` файл возвращается в `.plist.disabled`; уже включённые ранее агенты остаются включёнными.

## Этап 10 — Chromify v0.2.0, этап 2: режимы ресурсов, интерфейс и релиз

### Решение

Второй этап v0.2.0 добавил в бэкенд режимы ресурсов и собрал всё новое в интерфейсе. Режимы ресурсов — отдельный переключатель `Выкл · Авто · Эко · Макс`, независимый от тумблеров политик: выбранный режим хранится в `profile-state.json` и применяется к `com.google.Chrome` при запуске Chrome, а работающим рендерам сразу выдаётся подсказка планировщику через `taskpolicy`. Никакого `sudo` и `SIGKILL`: для закрытия Chrome используется только мягкий запрос.

### Сделано

- `state.rs`: `ResourceMode` (`off` / `auto` / `eco` / `max`) сохраняется в `~/.config/chromify/profile-state.json`.
- `policies.rs`: политики режимов — `off` удаляет все шесть ресурсных ключей; `auto` включает `HighEfficiencyModeEnabled`, `BatterySaverModeAvailability=1`, `NetworkPredictionOptions=0` и убирает discard/intensive-ключи; `eco` включает высокую эффективность, `Discard...` = 10, saver = 2, network = 2; `max` выключает высокую эффективность, saver = 0, network = 0, intensive = false, hardware acceleration = true. Команды `resource_mode_status` и `set_resource_mode`, `reset_all` возвращает режим в `off` и снимает удержание рендеров.
- `chrome.rs`: разбор PID процессов `Google Chrome Helper (Renderer)` и выдача подсказки `taskpolicy -b` для `eco`, `taskpolicy -B` для `off` и `max`; `auto` планировщик не трогает.
- Интерфейс: селектор профиля в шапке (когда профилей больше одного) и в карточках кэша, бэнгов и разрешений; сегментированный переключатель режима ресурсов с индикатором и подсказкой; три новых тумблера приватности; строка Google-агентов с числом активных и отключённых; карточка аудита разрешений с крестиком у каждого сайта и общим сбросом; одноразовое окно вместо тестового профиля; встроенный редактор, удаление и экспорт/импорт `!бэнгов`.
- Версия `0.2.0` выставлена в `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` и `src-tauri/Cargo.lock`.
- `README.md` переписан под v0.2.0 на английском и русском: новые возможности, ограничения, сборка, откат, раскладка проекта; скриншоты `v0.2.0-en.png` и `v0.2.0-ru.png` с `width="420"`.
- Скриншоты пересняты после переключения языка с паузой в 5 секунд и отведённым курсором: без всплывающей плашки, язык соответствует файлу.

### Проверки

- `npm test` — **15 passed, 0 failed**.
- `cargo test` — **73 passed, 0 failed, 11 ignored**.
- Живая проверка на реальном `com.google.Chrome`: значения политик для `Эко`, `Авто`, `Макс` совпали с ожидаемыми, затем режим возвращён в `Выкл`; `profile-state.json` показывает `"resourceMode": "off"`. Google-агенты не переключались.
- `npx tauri build` собрал `v0.2.0`; `/Applications/Chromify.app` обновлён, подписан ad hoc (`codesign --force --deep --sign -`), `codesign --verify --deep --strict` прошёл.
- `Chromify-macOS-AppleSilicon.dmg` пересобран из `/Applications/Chromify.app` через `hdiutil` (2,6 МБ), SHA-256 — `945732d3c45c313c6eff2b90a1b2c018a4718488f150de83f32721a07876431b`.
- `git diff --check` — чисто; `*.dmg` остаётся в `.gitignore` и в коммит не входит.

### Известные ограничения этапа

- DMG только `arm64` и подписан ad hoc, без нотаризации; после установки нужен `xattr -cr /Applications/Chromify.app`.
- Политики режима ресурсов Chrome читает при следующем запуске; подсказка `taskpolicy` действует на уже запущенные рендеры. Селектор профиля появляется только при нескольких профилях.
- Как и раньше, глобальная плашка «Управляется вашей организацией» — ожидаемое следствие локальных политик и исчезает после «Сбросить всё».


## Этап 11 — исправления сохранности данных (v0.2.0, обновление релиза)

### Решение

По итогам ревью исправлены пути разрешений современного Chrome, бэкапы разделены по профилям, запись файлов стала атомарной, SQLite-снимки — консистентными, а ошибки чтения `Web Data` больше не маскируются под пустой список. Добавлены восстановление из бэкапа и очистка заброшенных одноразовых профилей.

### Сделано

- `permissions.rs`: чтение, отзыв и сброс разрешений идут через `profile.content_settings.exceptions` с fallback на `profile.exceptions`; явные запреты (`setting: 2`) и остальные настройки не затрагиваются. Добавлена фикстура `src-tauri/tests/fixtures/chrome-preferences-modern.json`.
- `backup.rs`: бэкапы `Preferences.bak`, `Web Data.bak` и `backup.json` хранятся в `~/.config/chromify/backups/<валидированный профиль>/`; добавлены статус, страховочная копия и команда `restore_from_backup`, кнопка «Восстановить из бэкапа» в UI.
- `state.rs`: общий `write_atomic` (уникальный временный файл → flush + sync_all → права → rename), используется для `Preferences`, конфигов Chromify и метаданных.
- `bangs.rs`: чтение `Web Data` через SQLite Online Backup API с `PRAGMA integrity_check` и проверкой таблицы `keywords`; ошибки чтения возвращаются явно в API и UI.
- `chrome.rs`: реестр созданных одноразовых профилей, очистка заброшенных при старте Chromify; тесты очистки и распознавания процесса.
- README и словари EN/RU обновлены.

### Проверки

- `cargo test --manifest-path src-tauri/Cargo.toml` — **85 passed, 0 failed, 11 ignored**.
- `npm test` — **15 passed, 0 failed**.
- `npx tauri build` — собран `Chromify.app` v0.2.0 (ad-hoc, `codesign --verify --deep --strict` прошёл).
- Свежий DMG: `669fcc3aae933e2e621032055d5ce56fa5b5c1cfeaacc3e2091273e2c9ea8c18`; ZIP: `bf026b4ad0072dc774b4eca62e9deabd03ac6582989629a99d44ddd4d13ccaef`.
