export interface BangDraft {
  id: string;
  keyword: string;
  name: string;
  url: string;
}

export type BangDraftIssue =
  | { code: "shortInvalid" }
  | { code: "nameInvalid" }
  | { code: "urlInvalid" }
  | { code: "duplicate"; keyword: string; name: string };

/** Mirrors `normalize_keyword` in `src-tauri/src/bangs.rs`. */
export function normalizeBangKeyword(raw: string): string | null {
  const trimmed = raw.trim();
  if (!trimmed || /\s/.test(trimmed)) return null;
  const bare = trimmed.replace(/^!+/, "");
  return bare ? `!${bare}` : null;
}

export function validateBangDraft(
  draft: BangDraft,
  existing: ReadonlyArray<{ id: string; keyword: string; name: string }>,
): BangDraftIssue | null {
  const keyword = normalizeBangKeyword(draft.keyword);
  if (!keyword) return { code: "shortInvalid" };
  if (!draft.name.trim()) return { code: "nameInvalid" };
  const url = draft.url.trim();
  if (!url.includes("{searchTerms}") || !(url.startsWith("https://") || url.startsWith("http://"))) {
    return { code: "urlInvalid" };
  }
  const conflict = existing.find((bang) => bang.id !== draft.id && bang.keyword === keyword);
  if (conflict) return { code: "duplicate", keyword, name: conflict.name };
  return null;
}
