export const en = {
  "app.name": "Chromify",

  "titlebar.chromeRunning": "Chrome is running",
  "titlebar.chromeClosed": "Chrome is closed",
  "titlebar.checking": "Checking Chrome",
  "titlebar.language": "Interface language",

  "settings.general": "General",
  "settings.version": "Version",
  "settings.backgroundProcess": "Background process",
  "settings.none": "None",

  "chrome.title": "Google Chrome",
  "chrome.refresh": "Refresh Chrome status",
  "chrome.available": "Version {version}",
  "chrome.notDetected": "Not detected",
  "chrome.lastChecked": "Updated {time}",
  "chrome.restart": "Restart Chrome",
  "chrome.restartMeta": "Applies Chrome policies",
  "chrome.restartAction": "Restart",
  "chrome.restarting": "Restarting…",
  "chrome.open": "Open Chrome",
  "chrome.openAction": "Open",
  "chrome.opening": "Opening…",
  "chrome.testProfile": "Test profile",
  "chrome.testProfileMeta": "Separate user data",
  "chrome.testProfileAction": "Open",
  "chrome.launchingTest": "Opening…",
  "chrome.actionError": "Chrome action failed: {error}",

  "language.systemLocale": "macOS locale",

  "toast.restarting": "Restarting Chrome…",
  "toast.restarted": "Chrome is ready.",
  "toast.testOpened": "Test profile opened.",
  "toast.statusUpdated": "Chrome status updated.",
  "toast.languageChanged": "Language changed to English.",

  "common.notAvailable": "—",
} as const;

export type TranslationKey = keyof typeof en;

export const ru: Record<TranslationKey, string> = {
  "app.name": "Chromify",

  "titlebar.chromeRunning": "Chrome запущен",
  "titlebar.chromeClosed": "Chrome закрыт",
  "titlebar.checking": "Проверяем Chrome",
  "titlebar.language": "Язык интерфейса",

  "settings.general": "Общие",
  "settings.version": "Версия",
  "settings.backgroundProcess": "Фоновый процесс",
  "settings.none": "Нет",

  "chrome.title": "Google Chrome",
  "chrome.refresh": "Обновить статус Chrome",
  "chrome.available": "Версия {version}",
  "chrome.notDetected": "Не найдено",
  "chrome.lastChecked": "Обновлено {time}",
  "chrome.restart": "Перезапустить Chrome",
  "chrome.restartMeta": "Применяет политики Chrome",
  "chrome.restartAction": "Перезапустить",
  "chrome.restarting": "Перезапуск…",
  "chrome.open": "Открыть Chrome",
  "chrome.openAction": "Открыть",
  "chrome.opening": "Открытие…",
  "chrome.testProfile": "Тестовый профиль",
  "chrome.testProfileMeta": "Отдельные данные профиля",
  "chrome.testProfileAction": "Открыть",
  "chrome.launchingTest": "Открытие…",
  "chrome.actionError": "Не удалось выполнить действие: {error}",

  "language.systemLocale": "Локаль macOS",

  "toast.restarting": "Перезапускаем Chrome…",
  "toast.restarted": "Chrome готов.",
  "toast.testOpened": "Тестовый профиль открыт.",
  "toast.statusUpdated": "Статус Chrome обновлён.",
  "toast.languageChanged": "Язык переключён на русский.",

  "common.notAvailable": "—",
};

export const dictionaries: Record<"en" | "ru", Record<TranslationKey, string>> = {
  en,
  ru,
};
