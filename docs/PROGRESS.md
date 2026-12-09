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
- Собран дизайн «жидкого стекла»:
  - полупрозрачные стеклянные карточки, световые границы, мягкие блики;
  - плавные микро-анимации 120–150 мс;
  - адаптация под `prefers-reduced-motion`;
  - собственный CSS Chrome-маркер и squircle-иконка приложения.
- Реализована локализация EN/RU:
  - полные словари без пустых строк;
  - автоопределение `AppleLocale` macOS через Rust-команду `system_locale`;
  - мгновенный переключатель EN/RU в шапке и в карточке языка;
  - сохранение выбора в `localStorage`.
- Реализован контроль Chrome:
  - индикатор статуса «Chrome запущен / закрыт / проверка»;
  - Rust-детектор только главного процесса Chrome (без Helper-процессов);
  - отображение установленной версии Chrome;
  - кнопка «Перезапустить Chrome» (мягкое завершение + повторный запуск);
  - кнопка «Тестовый профиль» с `--user-data-dir=/tmp/chromify-test-profile`;
  - ручное обновление статуса и лёгкий polling раз в 5 секунд только при открытом окне.
- Добавлена кнопка выхода и подчёркнута философия on-demand / 0 MB в фоне.
- Подготовлена архитектура под следующие модули: отдельные Rust-модули (`chrome`, `locale`), отдельный frontend API-слой и словари.

### Ключевые файлы

Созданы:

- `package.json`, `package-lock.json`, `tsconfig.json`, `index.html`
- `src/main.ts` — сборка UI и состояние приложения
- `src/styles.css` — Liquid Glass дизайн
- `src/i18n/dictionaries.ts` — EN/RU словари
- `src/i18n/index.ts` — детектор локали и переводчик
- `src/lib/api.ts` — типизированный мост к Tauri
- `src-tauri/Cargo.toml`, `src-tauri/build.rs`
- `src-tauri/src/main.rs`, `src-tauri/src/lib.rs`
- `src-tauri/src/chrome.rs` — статус, перезапуск, тестовый профиль
- `src-tauri/src/locale.rs` — определение локали macOS
- `src-tauri/tauri.conf.json` — прозрачное окно и window effects
- `src-tauri/capabilities/default.json`
- `src-tauri/icons/*` — сгенерированный squircle app icon
- `scripts/generate-icon.py` — воспроизводимая генерация иконки
- `tests/i18n.test.mjs` — unit-тесты локализации
- `docs/screenshots/stage-1.png` — живой скриншот окна

### Технические решения

- Вместо тяжёлого bundler используется `tsc` + нативная ESM-загрузка. Это уменьшает размер фронтенда и зависимостей, не влияя на архитектуру Tauri.
- Мост к Rust реализован через стабильный `window.__TAURI_INTERNALS__.invoke`, без лишнего JS-пакета.
- Детектор Chrome использует `ps -axo comm=` и сравнивает только путь главного исполняемого файла, поэтому Helper/Renderer/GPU-процессы не создают ложный статус.
- Перезапуск Chrome сделан через `killall -TERM` с ожиданием до 8 секунд, затем `open -a "Google Chrome"`.
- Локаль читается через `defaults read -g AppleLocale`; предусмотрен fallback на `LANG` и `en_US`.

### Проверки

- `npm test` — **14 passed, 0 failed**.
  - локали `ru_RU`, `ru-RU`, `en_US`, `fr_FR`, пустая строка, `null`;
  - fallback на английский;
  - совпадение ключей EN/RU;
  - отсутствие пустых переводов;
  - интерполяция плейсхолдеров.
- `cargo test` — **6 passed, 0 failed**.
  - детектор главного процесса Chrome;
  - игнорирование Helper-процессов;
  - контракт JSON `{ running, version }`;
  - очистка локали от кавычек и `.UTF-8`.
- `npx tauri build --debug --no-bundle` — успешная сборка.
- Приложение запущено; окно активно; Chrome определён как запущенный, версия `158.0.8127.108`.
- Нативный скриншот снят через `screencapture -l 16374`:
  - `docs/screenshots/stage-1.png` (2080×1562 @2x).
- Автоопределение языка проверено на живом окне: macOS `ru_RU` → интерфейс автоматически открылся на русском.

### Известные ограничения этапа

- Модули А/Б/В/Г пока отображаются только как roadmap и будут реализованы на следующих этапах.
- Прямой запуск кнопки «Перезапустить Chrome» намеренно не выполнялся во время разработки, чтобы не закрыть пользовательские вкладки. Логика покрыта unit-тестом детектора; интеграционная проверка будет выполнена на тестовом профиле.
- Иконка приложения сгенерирована локально и пока не подписана.

## Следующий шаг — Этап 2

1. Реализовать Модуль А: загрузка/выбор иконки (`.png`, `.jpg`, `.webp`, `.icns`) + Drag & Drop.
2. Написать Rust-генератор macOS squircle: прозрачные углы, внутренние поля ~10%, ресайз.
3. Сделать живой preview в мини-Dock (Finder, Safari, Chrome).
4. Установить иконку через `NSWorkspace::setIcon_forFile_options`, обновить Dock.
5. Добавить возврат родной иконки, backup исходной иконки.
6. Unit-тесты squircle/ресайза + скриншот `docs/screenshots/stage-2.png`.
