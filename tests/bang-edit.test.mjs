import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { normalizeBangKeyword, validateBangDraft } from "../dist/lib/bang-edit.js";

const draft = (overrides = {}) => ({
  id: "builtin-tr",
  keyword: "!ytr",
  name: "Translate",
  url: "https://translate.google.com/?text={searchTerms}",
  ...overrides,
});

const existing = [
  { id: "builtin-tr", keyword: "!tr", name: "Translate" },
  { id: "builtin-yt", keyword: "!yt", name: "YouTube" },
];

describe("bang keyword normalization", () => {
  it("adds the leading bang and trims whitespace", () => {
    assert.equal(normalizeBangKeyword("abc"), "!abc");
    assert.equal(normalizeBangKeyword("  !abc  "), "!abc");
    assert.equal(normalizeBangKeyword("!!abc"), "!abc");
  });

  it("rejects empty keywords and keywords with spaces", () => {
    assert.equal(normalizeBangKeyword(""), null);
    assert.equal(normalizeBangKeyword("   "), null);
    assert.equal(normalizeBangKeyword("!"), null);
    assert.equal(normalizeBangKeyword("!a b"), null);
  });
});

describe("bang edit draft validation", () => {
  it("accepts a renamed keyword and allows keeping its own keyword", () => {
    assert.equal(validateBangDraft(draft(), existing), null);
    assert.equal(validateBangDraft(draft({ keyword: "!tr" }), existing), null);
  });

  it("reports a duplicate keyword with its owner", () => {
    assert.deepEqual(validateBangDraft(draft({ keyword: "yt" }), existing), {
      code: "duplicate",
      keyword: "!yt",
      name: "YouTube",
    });
  });

  it("reports invalid short names, names and URLs", () => {
    assert.deepEqual(validateBangDraft(draft({ keyword: "a b" }), existing), {
      code: "shortInvalid",
    });
    assert.deepEqual(validateBangDraft(draft({ name: "  " }), existing), { code: "nameInvalid" });
    assert.deepEqual(validateBangDraft(draft({ url: "https://example.com/" }), existing), {
      code: "urlInvalid",
    });
    assert.deepEqual(validateBangDraft(draft({ url: "ftp://example.com/?q={searchTerms}" }), existing), {
      code: "urlInvalid",
    });
  });
});
