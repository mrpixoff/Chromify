import { dictionaries, en, type TranslationKey } from "./dictionaries.js";

export type Language = "en" | "ru";

export const SUPPORTED_LANGUAGES: readonly Language[] = ["en", "ru"];

/**
 * Maps a macOS locale or BCP-47 tag to one of Chromify's languages.
 * Returns null for languages we do not support yet, so callers can decide
 * whether to use the English fallback.
 */
export function languageFromTag(tag: string | null | undefined): Language | null {
  if (!tag) return null;
  const base = tag.trim().toLowerCase().replace(/_/g, "-").split("-")[0];
  if (base === "ru") return "ru";
  if (base === "en") return "en";
  return null;
}

export function resolveLanguage(tag: string | null | undefined): Language {
  return languageFromTag(tag) ?? "en";
}

export function translate(language: Language, key: TranslationKey): string {
  return dictionaries[language][key] ?? en[key];
}

export function createTranslator(language: Language): (key: TranslationKey) => string {
  return (key) => translate(language, key);
}

export function interpolate(template: string, values: Record<string, string | number>): string {
  return template.replace(/\{(\w+)\}/g, (_, name: string) => String(values[name] ?? `{${name}}`));
}

export type { TranslationKey };
