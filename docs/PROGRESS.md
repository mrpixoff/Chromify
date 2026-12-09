# Chromify — журнал прогресса

> Правило проекта: перед продолжением работы после паузы сначала прочитать этот файл.

## Текущий статус

**Этап 1 завершён. Ожидаем команду «продолжай» для Этапа 2.**

- Продукт: нативная macOS-утилита Chromify на Tauri 2 + чистый TypeScript/HTML/CSS.
- Архитектура: без фоновых демонов, без Menu Bar extra; окно запускается по требованию.
- Приложение: `/Users/aayulin/Chromify`.
- Git: локальный репозиторий инициализирован.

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

## Следующий шаг — Этап 2

1. Реализовать Модуль А: загрузка/выбор иконки (`.png`, `.jpg`, `.webp`, `.icns`) + Drag & Drop.
2. Написать Rust-генератор macOS squircle: прозрачные углы, внутренние поля ~10%, ресайз.
3. Сделать живой preview в мини-Dock (Finder, Safari, Chrome).
4. Установить иконку через `NSWorkspace::setIcon_forFile_options`, обновить Dock.
5. Добавить возврат родной иконки, backup исходной иконки.
6. Unit-тесты squircle/ресайза + скриншот `docs/screenshots/stage-2.png`.
