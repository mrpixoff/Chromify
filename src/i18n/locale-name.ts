/**
 * Turns a macOS locale code such as `ru_RU` into a human-readable name,
 * e.g. "Russian (Russia)" or "русский (Россия)".
 */
export function localeDisplayName(locale: string, interfaceLanguage: "en" | "ru"): string {
  const parts = locale.replace(/_/g, "-").split("-");
  const languageCode = parts[0];
  const regionCode = parts[1];

  try {
    const languageName = new Intl.DisplayNames([interfaceLanguage], {
      type: "language",
    }).of(languageCode);

    if (!languageName) return locale;
    if (!regionCode) return languageName;

    const regionName = new Intl.DisplayNames([interfaceLanguage], {
      type: "region",
    }).of(regionCode.toUpperCase());

    return regionName ? `${languageName} (${regionName})` : languageName;
  } catch {
    return locale;
  }
}
