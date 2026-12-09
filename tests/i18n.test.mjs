import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { en, ru } from "../dist/i18n/dictionaries.js";
import { localeDisplayName } from "../dist/i18n/locale-name.js";
import {
  createTranslator,
  interpolate,
  languageFromTag,
  resolveLanguage,
  SUPPORTED_LANGUAGES,
  translate,
} from "../dist/i18n/index.js";

describe("macOS locale detection", () => {
  const cases = [
    ["ru_RU", "ru"],
    ["ru-RU", "ru"],
    ["RU", "ru"],
    ["en_US", "en"],
    ["en-GB", "en"],
    ["fr_FR", null],
    ["", null],
    [null, null],
  ];

  for (const [tag, expected] of cases) {
    it(`maps ${String(tag)} to ${String(expected)}`, () => {
      assert.equal(languageFromTag(tag), expected);
    });
  }

  it("falls back to English for unsupported macOS locales", () => {
    assert.equal(resolveLanguage("de_DE"), "en");
    assert.equal(resolveLanguage(undefined), "en");
  });

  it("advertises only complete dictionaries", () => {
    assert.deepEqual(SUPPORTED_LANGUAGES, ["en", "ru"]);
  });
});

describe("translation dictionaries", () => {
  it("have exactly the same keys", () => {
    assert.deepEqual(Object.keys(ru).sort(), Object.keys(en).sort());
  });

  it("contain no empty strings", () => {
    for (const dictionary of [en, ru]) {
      for (const value of Object.values(dictionary)) {
        assert.ok(value.trim().length > 0);
      }
    }
  });

  it("translate in both languages", () => {
    assert.equal(createTranslator("en")("chrome.restart"), "Restart Chrome");
    assert.equal(createTranslator("ru")("chrome.restart"), "Перезапустить Chrome");
    assert.equal(translate("en", "app.name"), "Chromify");
  });

  it("interpolates values and keeps unknown placeholders visible", () => {
    assert.equal(interpolate("Updated {time}", { time: "12:40" }), "Updated 12:40");
    assert.equal(interpolate("Version {version}", {}), "Version {version}");
  });

  it("turns raw macOS locale codes into readable names", () => {
    assert.equal(localeDisplayName("ru_RU", "en"), "Russian (Russia)");
    assert.equal(localeDisplayName("ru_RU", "ru"), "русский (Россия)");
    assert.equal(localeDisplayName("en_US", "en"), "English (United States)");
  });
});
