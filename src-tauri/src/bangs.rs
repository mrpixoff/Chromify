use crate::backup;
use crate::profile;
use crate::state::{self, SnapshotBang};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Built-in omnibox keywords. Each one is a real Chrome custom search engine:
/// typing the keyword, then Tab (or Space), searches with that site.
struct Builtin {
    id: &'static str,
    keyword: &'static str,
    name: &'static str,
    url: &'static str,
}

const BUILTINS: &[Builtin] = &[
    Builtin { id: "g", keyword: "!g", name: "Google", url: "https://www.google.com/search?q={searchTerms}" },
    Builtin { id: "ya", keyword: "!ya", name: "Яндекс", url: "https://yandex.ru/search/?text={searchTerms}" },
    Builtin { id: "ddg", keyword: "!ddg", name: "DuckDuckGo", url: "https://duckduckgo.com/?q={searchTerms}" },
    Builtin { id: "b", keyword: "!b", name: "Bing", url: "https://www.bing.com/search?q={searchTerms}" },
    Builtin { id: "br", keyword: "!br", name: "Brave Search", url: "https://search.brave.com/search?q={searchTerms}" },
    Builtin { id: "px", keyword: "!px", name: "Perplexity", url: "https://www.perplexity.ai/search?q={searchTerms}" },
    Builtin { id: "gpt", keyword: "!gpt", name: "ChatGPT", url: "https://chatgpt.com/?q={searchTerms}" },
    Builtin { id: "cl", keyword: "!cl", name: "Claude", url: "https://claude.ai/new?q={searchTerms}" },
    Builtin { id: "gm", keyword: "!gm", name: "Gemini", url: "https://gemini.google.com/app?q={searchTerms}" },
    Builtin { id: "ds", keyword: "!ds", name: "DeepSeek", url: "https://chat.deepseek.com/?q={searchTerms}" },
    Builtin { id: "yt", keyword: "!yt", name: "YouTube", url: "https://www.youtube.com/results?search_query={searchTerms}" },
    Builtin { id: "ytm", keyword: "!ytm", name: "YouTube Music", url: "https://music.youtube.com/search?q={searchTerms}" },
    Builtin { id: "tw", keyword: "!tw", name: "Twitch", url: "https://www.twitch.tv/search?term={searchTerms}" },
    Builtin { id: "vk", keyword: "!vk", name: "VK Видео", url: "https://vk.com/video?q={searchTerms}" },
    Builtin { id: "kp", keyword: "!kp", name: "Кинопоиск", url: "https://www.kinopoisk.ru/index.php?kp_query={searchTerms}" },
    Builtin { id: "imdb", keyword: "!imdb", name: "IMDb", url: "https://www.imdb.com/find/?q={searchTerms}" },
    Builtin { id: "sp", keyword: "!sp", name: "Spotify", url: "https://open.spotify.com/search/{searchTerms}" },
    Builtin { id: "ym", keyword: "!ym", name: "Яндекс Музыка", url: "https://music.yandex.ru/search?text={searchTerms}" },
    Builtin { id: "gh", keyword: "!gh", name: "GitHub", url: "https://github.com/search?q={searchTerms}" },
    Builtin { id: "gl", keyword: "!gl", name: "GitLab", url: "https://gitlab.com/search?search={searchTerms}" },
    Builtin { id: "so", keyword: "!so", name: "Stack Overflow", url: "https://stackoverflow.com/search?q={searchTerms}" },
    Builtin { id: "mdn", keyword: "!mdn", name: "MDN", url: "https://developer.mozilla.org/en-US/search?q={searchTerms}" },
    Builtin { id: "rs", keyword: "!rs", name: "docs.rs", url: "https://docs.rs/releases/search?query={searchTerms}" },
    Builtin { id: "cr", keyword: "!cr", name: "crates.io", url: "https://crates.io/search?q={searchTerms}" },
    Builtin { id: "npm", keyword: "!npm", name: "npm", url: "https://www.npmjs.com/search?q={searchTerms}" },
    Builtin { id: "pypi", keyword: "!pypi", name: "PyPI", url: "https://pypi.org/search/?q={searchTerms}" },
    Builtin { id: "arch", keyword: "!arch", name: "ArchWiki", url: "https://wiki.archlinux.org/index.php?search={searchTerms}" },
    Builtin { id: "hn", keyword: "!hn", name: "Hacker News", url: "https://hn.algolia.com/?q={searchTerms}" },
    Builtin { id: "hf", keyword: "!hf", name: "Hugging Face", url: "https://huggingface.co/models?search={searchTerms}" },
    Builtin { id: "w", keyword: "!w", name: "Wikipedia (RU)", url: "https://ru.wikipedia.org/w/index.php?search={searchTerms}" },
    Builtin { id: "wen", keyword: "!wen", name: "Wikipedia (EN)", url: "https://en.wikipedia.org/w/index.php?search={searchTerms}" },
    Builtin { id: "tr", keyword: "!tr", name: "Яндекс Переводчик", url: "https://translate.yandex.ru/?text={searchTerms}" },
    Builtin { id: "gtr", keyword: "!gtr", name: "Google Translate", url: "https://translate.google.com/?text={searchTerms}" },
    Builtin { id: "dl", keyword: "!dl", name: "DeepL", url: "https://www.deepl.com/translator#auto/en/{searchTerms}" },
    Builtin { id: "r", keyword: "!r", name: "Reddit", url: "https://www.reddit.com/search/?q={searchTerms}" },
    Builtin { id: "hb", keyword: "!hb", name: "Хабр", url: "https://habr.com/ru/search/?q={searchTerms}" },
    Builtin { id: "ymap", keyword: "!ymap", name: "Яндекс Карты", url: "https://yandex.ru/maps/?text={searchTerms}" },
    Builtin { id: "gmap", keyword: "!gmap", name: "Google Maps", url: "https://www.google.com/maps/search/{searchTerms}" },
    Builtin { id: "oz", keyword: "!oz", name: "Ozon", url: "https://www.ozon.ru/search/?text={searchTerms}" },
    Builtin { id: "wb", keyword: "!wb", name: "Wildberries", url: "https://www.wildberries.ru/catalog/0/search.aspx?search={searchTerms}" },
];

/// Chrome 158 expects a normal UUID in `sync_guid`. Chromify uses a valid URL
/// in `originating_url` as the ownership marker instead of a made-up GUID.
const ORIGIN_URL: &str = "chromify://bang";
const MANAGED_FILE: &str = "bangs-managed.json";
const MANAGED_DIR: &str = "bangs-managed";
const CUSTOM_FILE: &str = "bangs-custom.json";
const OVERRIDES_FILE: &str = "bangs-overrides.json";
const EXPORT_FORMAT: &str = "chromify.bangs";
const EXPORT_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CustomBang {
    id: String,
    keyword: String,
    name: String,
    url: String,
}

/// Edits to a built-in bang. Kept separately from the hard-coded defaults so
/// every built-in can be renamed, re-keyed or re-pointed without losing the
/// immutable fallback.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BangOverride {
    id: String,
    keyword: String,
    name: String,
    url: String,
}

#[derive(Debug, Clone)]
struct BangDef {
    id: String,
    keyword: String,
    name: String,
    url: String,
    builtin: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BangBundle {
    format: String,
    version: u32,
    bangs: Vec<BundleBang>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BundleBang {
    #[serde(default)]
    id: Option<String>,
    keyword: String,
    name: String,
    url: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BangState {
    pub id: String,
    pub keyword: String,
    pub name: String,
    pub url: String,
    pub builtin: bool,
    pub selected: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BangsStatus {
    pub bangs: Vec<BangState>,
    pub chrome_running: bool,
    pub backup_available: bool,
    pub managed_count: usize,
    pub profile_name: String,
    pub missing_count: usize,
    pub missing_keywords: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreOutcome {
    pub restored: usize,
    pub relaunched: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct ManagedRow {
    id: i64,
    keyword: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct Managed {
    rows: Vec<ManagedRow>,
}

#[derive(Debug, Deserialize)]
struct KeywordRow {
    id: i64,
    keyword: String,
    originating_url: Option<String>,
}

impl KeywordRow {
    fn is_chromify_owned(&self) -> bool {
        self.originating_url.as_deref() == Some(ORIGIN_URL)
    }
}

fn row_matches_managed(row: &KeywordRow, entry: &ManagedRow) -> bool {
    row.id == entry.id && row.keyword == entry.keyword && row.is_chromify_owned()
}

/// Chrome stores timestamps as Windows FILETIME (100 ns ticks since 1601).
fn now_filetime() -> i64 {
    const WINDOWS_EPOCH_OFFSET_SECS: i64 = 11_644_473_600;
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| (d.as_secs() as i64 + WINDOWS_EPOCH_OFFSET_SECS).saturating_mul(10_000_000))
        .unwrap_or(0)
}

/// Formats 16 random bytes as an RFC 4122 UUID, setting the v4 version and
/// variant bits. No clock or process counter participates in the value.
fn uuid_v4_from_bytes(mut bytes: [u8; 16]) -> String {
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// Generates a UUID v4 from the operating system random source. A random
/// source failure is returned to the caller; it must never fall back to a
/// timestamp/counter value that could collide when the clock is frozen.
fn random_uuid() -> Result<String, String> {
    let mut bytes = [0_u8; 16];
    let mut random = fs::File::open("/dev/urandom")
        .map_err(|error| format!("Could not open the system random source: {error}"))?;
    random
        .read_exact(&mut bytes)
        .map_err(|error| format!("Could not read system randomness: {error}"))?;
    Ok(uuid_v4_from_bytes(bytes))
}

fn new_sync_guid() -> Result<String, String> {
    random_uuid()
}

fn chrome_root() -> Result<PathBuf, String> {
    if let Some(root) = std::env::var_os("CHROMIFY_CHROME_ROOT") {
        return Ok(PathBuf::from(root));
    }
    let home = std::env::var_os("HOME").ok_or("HOME is not set")?;
    Ok(PathBuf::from(home)
        .join("Library")
        .join("Application Support")
        .join("Google")
        .join("Chrome"))
}

fn config_dir() -> Result<PathBuf, String> {
    state::config_dir()
}

fn web_data_path_for(
    root: &Path,
    selected: &profile::ActiveProfile,
) -> Result<PathBuf, String> {
    let profile_dir = selected.path(root)?;
    profile::resolve_relative_path(&profile_dir, "Web Data")
}

#[cfg(test)]
fn web_data_path(root: &Path) -> PathBuf {
    let selected = profile::try_active_profile(root).expect("valid test Chrome profile");
    web_data_path_for(root, &selected).expect("valid test Chrome profile")
}

/// Quotes a value for SQLite's single-quoted string syntax.
fn sql_text(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn run_sql(db: &Path, sql: &str) -> Result<String, String> {
    let mut child = Command::new("/usr/bin/sqlite3")
        .args(["-batch", "-json", "-bail"])
        .arg(db)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Could not start sqlite3: {error}"))?;
    if let Some(stdin) = child.stdin.as_mut() {
        stdin
            .write_all(sql.as_bytes())
            .map_err(|error| format!("Could not talk to sqlite3: {error}"))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("sqlite3 failed: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "sqlite3: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

fn read_keywords(db: &Path) -> Result<Vec<KeywordRow>, String> {
    let sql = "SELECT id, keyword, originating_url FROM keywords;";
    let raw = run_sql(db, sql)?;
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str::<Vec<KeywordRow>>(raw)
        .map_err(|error| format!("Could not read Chrome keywords: {error}"))
}

/// Reads the database through a consistent SQLite Online Backup snapshot so it
/// never locks or observes Chrome's live writes. A missing, locked or corrupt
/// database becomes an explicit error instead of an empty keyword list.
fn read_keywords_copy(db: &Path) -> Result<Vec<KeywordRow>, String> {
    // Check the browser state before touching Web Data or creating a backup
    // snapshot, so a locked database never leaks a raw SQLite error.
    crate::chrome::ensure_chrome_closed()?;
    if !db.is_file() {
        return Err("Chrome's Web Data database was not found.".to_string());
    }
    let snapshot = backup::snapshot_web_data(db)?;
    read_keywords(&snapshot.db)
}

fn missing_at_for(
    root: &Path,
    config: &Path,
    selected: &profile::ActiveProfile,
) -> Result<Vec<SnapshotBang>, String> {
    crate::chrome::ensure_chrome_closed()?;
    let bangs = state::load_bangs(config, &selected.dir)?;
    if bangs.is_empty() {
        return Ok(Vec::new());
    }
    let existing = read_keywords_copy(&web_data_path_for(root, selected)?)?;
    Ok(bangs
        .into_iter()
        .filter(|bang| !existing.iter().any(|row| row.keyword == bang.keyword))
        .collect())
}

fn missing_at(root: &Path, config: &Path) -> Result<Vec<SnapshotBang>, String> {
    let selected = profile::try_active_profile(root)?;
    missing_at_for(root, config, &selected)
}

fn managed_path(config: &Path, selected: &profile::ActiveProfile) -> Result<PathBuf, String> {
    if !profile::profile_dir_name(&selected.dir) {
        return Err(format!(
            "Invalid Chrome profile folder name for bangs manifest: {:?}",
            selected.dir
        ));
    }
    Ok(config
        .join(MANAGED_DIR)
        .join(format!("{}.json", selected.dir)))
}

fn parse_managed(raw: &str, profile_dir: &str) -> Result<Managed, String> {
    serde_json::from_str(raw)
        .map_err(|error| format!("Could not read bangs manifest for {profile_dir}: {error}"))
}

fn load_managed(
    config: &Path,
    selected: &profile::ActiveProfile,
) -> Result<Managed, String> {
    let path = managed_path(config, selected)?;
    match fs::read_to_string(&path) {
        Ok(raw) => parse_managed(&raw, &selected.dir),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if selected.dir == "Default" {
                // The old global manifest belonged to the default profile in
                // the original format. Never use it as a fallback for another
                // profile, where SQLite row IDs are unrelated.
                let legacy = config.join(MANAGED_FILE);
                if legacy.is_file() {
                    let raw = fs::read_to_string(&legacy)
                        .map_err(|error| format!("Could not read legacy bangs manifest: {error}"))?;
                    return parse_managed(&raw, "Default");
                }
            }
            Ok(Managed::default())
        }
        Err(error) => Err(format!(
            "Could not read bangs manifest for {}: {error}",
            selected.dir
        )),
    }
}

fn save_managed(
    config: &Path,
    selected: &profile::ActiveProfile,
    managed: &Managed,
) -> Result<(), String> {
    let path = managed_path(config, selected)?;
    let raw = serde_json::to_string_pretty(managed)
        .map_err(|error| format!("Could not encode the managed list: {error}"))?;
    state::write_atomic(&path, raw.as_bytes())
        .map_err(|error| format!("Could not save the managed list: {error}"))
}

fn load_custom(config: &Path) -> Result<Vec<CustomBang>, String> {
    let path = config.join(CUSTOM_FILE);
    match fs::read_to_string(&path) {
        Ok(raw) => serde_json::from_str(&raw).map_err(|error| {
            format!("Could not read custom search engines {}: {error}", path.display())
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(format!(
            "Could not read custom search engines {}: {error}",
            path.display()
        )),
    }
}

fn save_custom(config: &Path, custom: &[CustomBang]) -> Result<(), String> {
    let path = config.join(CUSTOM_FILE);
    let raw = serde_json::to_string_pretty(custom)
        .map_err(|error| format!("Could not encode custom search engines: {error}"))?;
    state::write_atomic(&path, raw.as_bytes())
        .map_err(|error| format!("Could not save custom search engines: {error}"))
}

fn load_overrides(config: &Path) -> Result<Vec<BangOverride>, String> {
    let path = config.join(OVERRIDES_FILE);
    match fs::read_to_string(&path) {
        Ok(raw) => serde_json::from_str(&raw).map_err(|error| {
            format!("Could not read bang overrides {}: {error}", path.display())
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(format!(
            "Could not read bang overrides {}: {error}",
            path.display()
        )),
    }
}

fn save_overrides(config: &Path, overrides: &[BangOverride]) -> Result<(), String> {
    let path = config.join(OVERRIDES_FILE);
    let raw = serde_json::to_string_pretty(overrides)
        .map_err(|error| format!("Could not encode bang overrides: {error}"))?;
    state::write_atomic(&path, raw.as_bytes())
        .map_err(|error| format!("Could not save bang overrides: {error}"))
}

fn compose(overrides: &[BangOverride], custom: &[CustomBang]) -> Vec<BangDef> {
    let mut bangs: Vec<BangDef> = BUILTINS
        .iter()
        .map(|item| {
            let edited = overrides.iter().find(|entry| entry.id == item.id);
            BangDef {
                id: item.id.to_string(),
                keyword: edited
                    .map(|entry| entry.keyword.clone())
                    .unwrap_or_else(|| item.keyword.to_string()),
                name: edited
                    .map(|entry| entry.name.clone())
                    .unwrap_or_else(|| item.name.to_string()),
                url: edited
                    .map(|entry| entry.url.clone())
                    .unwrap_or_else(|| item.url.to_string()),
                builtin: true,
            }
        })
        .collect();

    bangs.extend(custom.iter().map(|item| BangDef {
        id: item.id.clone(),
        keyword: item.keyword.clone(),
        name: item.name.clone(),
        url: item.url.clone(),
        builtin: false,
    }));
    bangs
}

fn all_bangs(config: &Path) -> Result<Vec<BangDef>, String> {
    Ok(compose(
        &load_overrides(config)?,
        &load_custom(config)?,
    ))
}

fn duplicate_keyword(bangs: &[BangDef]) -> Option<String> {
    let mut keywords: Vec<&str> = bangs.iter().map(|bang| bang.keyword.as_str()).collect();
    keywords.sort_unstable();
    keywords
        .windows(2)
        .find(|pair| pair[0] == pair[1])
        .map(|pair| pair[0].to_string())
}

fn new_custom_id() -> Result<String, String> {
    Ok(format!("custom-{}", random_uuid()?))
}

fn backup_available(config: &Path, selected: &profile::ActiveProfile) -> bool {
    backup::web_data_available(config, selected)
}

fn ensure_backup_for(
    root: &Path,
    config: &Path,
    selected: &profile::ActiveProfile,
) -> Result<(), String> {
    crate::chrome::ensure_chrome_closed()?;
    let source = web_data_path_for(root, selected)?;
    backup::ensure_web_data_backup(config, selected, &source)?;
    Ok(())
}

fn status_at_for(
    root: &Path,
    config: &Path,
    selected: &profile::ActiveProfile,
) -> Result<BangsStatus, String> {
    let db = web_data_path_for(root, selected)?;
    let existing = read_keywords_copy(&db)?;
    let existing_keywords: Vec<&str> = existing.iter().map(|row| row.keyword.as_str()).collect();
    let managed = load_managed(config, selected)?;
    let missing = missing_at_for(root, config, selected)?;

    let bangs: Vec<BangState> = all_bangs(config)?
        .into_iter()
        .map(|bang| BangState {
            selected: existing_keywords
                .iter()
                .any(|keyword| *keyword == bang.keyword),
            id: bang.id,
            keyword: bang.keyword,
            name: bang.name,
            url: bang.url,
            builtin: bang.builtin,
        })
        .collect();

    Ok(BangsStatus {
        bangs,
        chrome_running: crate::chrome::is_running(),
        backup_available: backup_available(config, selected),
        managed_count: managed.rows.len(),
        profile_name: selected.name.clone(),
        missing_keywords: missing.iter().map(|bang| bang.keyword.clone()).collect(),
        missing_count: missing.len(),
    })
}

#[cfg(test)]
fn status_at(root: &Path, config: &Path) -> Result<BangsStatus, String> {
    let selected = profile::try_active_profile(root)?;
    status_at_for(root, config, &selected)
}

fn apply_at_for(
    root: &Path,
    config: &Path,
    selected: &profile::ActiveProfile,
    ids: &[String],
) -> Result<BangsStatus, String> {
    crate::chrome::ensure_chrome_closed()?;
    let db = web_data_path_for(root, selected)?;
    if !db.is_file() {
        return Err("Chrome's Web Data database was not found.".to_string());
    }

    ensure_backup_for(root, config, selected)?;
    let existing = read_keywords(&db)?;
    let mut managed = load_managed(config, selected)?;
    let managed_before = managed.clone();
    let stamp = now_filetime();

    let available = all_bangs(config)?;
    let mut desired = Vec::with_capacity(ids.len());
    for id in ids {
        let bang = available
            .iter()
            .find(|bang| &bang.id == id)
            .cloned()
            .ok_or_else(|| format!("Unknown bang: {id}"))?;
        if desired.iter().any(|existing: &BangDef| existing.id == bang.id) {
            return Err(format!("Bang {id} was selected more than once."));
        }
        desired.push(bang);
    }
    if let Some(keyword) = duplicate_keyword(&desired) {
        return Err(format!("The selection contains “{keyword}” twice."));
    }

    // Keywords that did not exist before are the only rows we may adopt into
    // the managed manifest; pre-existing user rows stay untouched.
    let newly_inserted: Vec<String> = desired
        .iter()
        .map(|bang| bang.keyword.clone())
        .filter(|keyword| !existing.iter().any(|row| &row.keyword == keyword))
        .collect();

    let mut statements = String::from("BEGIN;\n");

    for bang in &desired {
        if let Some(row) = existing.iter().find(|row| row.keyword == bang.keyword) {
            // Only refresh rows Chromify already owns. A keyword the user made
            // by hand is left exactly as it is.
            if managed
                .rows
                .iter()
                .any(|entry| row_matches_managed(row, entry))
            {
                statements.push_str(&format!(
                    "UPDATE keywords SET short_name={}, url={}, originating_url={}, safe_for_autoreplace=0, is_active=1, last_modified={} WHERE id={} AND keyword={} AND originating_url={};\n",
                    sql_text(&bang.name),
                    sql_text(&bang.url),
                    sql_text(ORIGIN_URL),
                    stamp,
                    row.id,
                    sql_text(&row.keyword),
                    sql_text(ORIGIN_URL)
                ));
            }
            continue;
        }

        statements.push_str(&format!(
            "INSERT INTO keywords (short_name, keyword, favicon_url, url, originating_url, safe_for_autoreplace, created_by_policy, is_active, last_modified, date_created, sync_guid) VALUES ({}, {}, '', {}, {}, 0, 0, 1, {}, {}, {});\n",
            sql_text(&bang.name),
            sql_text(&bang.keyword),
            sql_text(&bang.url),
            sql_text(ORIGIN_URL),
            stamp,
            stamp,
            sql_text(&new_sync_guid()?)
        ));
    }

    // Drop Chromify rows that are no longer selected.
    let removed: Vec<ManagedRow> = managed
        .rows
        .iter()
        .filter(|entry| !desired.iter().any(|bang| bang.keyword == entry.keyword))
        .cloned()
        .collect();
    managed.rows.retain(|entry| {
        let keep = desired.iter().any(|bang| bang.keyword == entry.keyword);
        if !keep {
            statements.push_str(&format!(
                "DELETE FROM keywords WHERE id={} AND keyword={} AND originating_url={};\n",
                entry.id,
                sql_text(&entry.keyword),
                sql_text(ORIGIN_URL)
            ));
        }
        keep
    });

    statements.push_str("COMMIT;\n");
    run_sql(&db, &statements)?;

    // Re-read rows so the manifest tracks only rows owned by Chromify in this
    // exact database. A matching SQLite id alone is never sufficient.
    let after = read_keywords(&db)?;
    for entry in &managed_before.rows {
        let should_remain = desired.iter().any(|bang| bang.keyword == entry.keyword);
        let still_present = after
            .iter()
            .any(|row| row_matches_managed(row, entry));
        if should_remain && !still_present {
            return Err(format!(
                "Chrome did not apply the update for {}; refusing to report success.",
                entry.keyword
            ));
        }
        if !should_remain && still_present {
            return Err(format!(
                "Chrome did not delete {}; refusing to report success.",
                entry.keyword
            ));
        }
    }
    for entry in &removed {
        if after
            .iter()
            .any(|row| row_matches_managed(row, entry))
        {
            return Err(format!(
                "Chrome did not delete {}; refusing to report success.",
                entry.keyword
            ));
        }
    }
    for keyword in &newly_inserted {
        let row = after
            .iter()
            .find(|row| &row.keyword == keyword && row.is_chromify_owned())
            .ok_or_else(|| {
                format!("Chrome did not insert {keyword}; refusing to report success.")
            })?;
        if !managed
            .rows
            .iter()
            .any(|entry| row_matches_managed(row, entry))
        {
            managed.rows.push(ManagedRow {
                id: row.id,
                keyword: keyword.clone(),
            });
        }
    }
    // Forget rows that vanished or whose keyword/origin no longer matches.
    managed
        .rows
        .retain(|entry| after.iter().any(|row| row_matches_managed(row, entry)));
    save_managed(config, selected, &managed)?;

    let snapshot = desired
        .iter()
        .map(|bang| SnapshotBang {
            id: bang.id.clone(),
            keyword: bang.keyword.clone(),
            name: bang.name.clone(),
            url: bang.url.clone(),
            builtin: bang.builtin,
        })
        .collect();
    state::update_bangs_for_profile(config, &selected.dir, snapshot)?;

    status_at_for(root, config, selected)
}

#[cfg(test)]
fn apply_at(root: &Path, config: &Path, ids: &[String]) -> Result<BangsStatus, String> {
    let selected = profile::try_active_profile(root)?;
    apply_at_for(root, config, &selected, ids)
}

fn reset_at_for(
    root: &Path,
    config: &Path,
    selected: &profile::ActiveProfile,
) -> Result<BangsStatus, String> {
    crate::chrome::ensure_chrome_closed()?;
    let db = web_data_path_for(root, selected)?;
    if !db.is_file() {
        return Err("Chrome's Web Data database was not found; refusing to clear bangs.".to_string());
    }
    let managed = load_managed(config, selected)?;
    let mut statements = String::from("BEGIN;\n");
    for entry in &managed.rows {
        statements.push_str(&format!(
            "DELETE FROM keywords WHERE id={} AND keyword={} AND originating_url={};\n",
            entry.id,
            sql_text(&entry.keyword),
            sql_text(ORIGIN_URL)
        ));
    }
    statements.push_str("COMMIT;\n");
    run_sql(&db, &statements)?;

    // A successful sqlite exit is not enough: verify that none of the rows
    // Chromify owned survive. Otherwise a no-op delete could be reported as a
    // successful reset.
    let after = read_keywords(&db)?;
    if managed
        .rows
        .iter()
        .any(|entry| after.iter().any(|row| row_matches_managed(row, entry)))
    {
        return Err("Chrome did not remove all Chromify-managed bang rows.".to_string());
    }

    save_managed(config, selected, &Managed::default())?;
    state::update_bangs_for_profile(config, &selected.dir, Vec::new())?;
    state::clear_sync_state(config)?;
    status_at_for(root, config, selected)
}

#[cfg(test)]
fn reset_at(root: &Path, config: &Path) -> Result<BangsStatus, String> {
    let selected = profile::try_active_profile(root)?;
    reset_at_for(root, config, &selected)
}

fn normalize_keyword(short: &str) -> Result<String, String> {
    let trimmed = short.trim();
    if trimmed.is_empty() {
        return Err("Enter a short name, for example “!abc”.".to_string());
    }
    if trimmed.chars().any(char::is_whitespace) {
        return Err("The short name cannot contain spaces.".to_string());
    }
    let bare = trimmed.trim_start_matches('!');
    if bare.is_empty() {
        return Err("The short name needs letters or digits after “!”.".to_string());
    }
    Ok(format!("!{bare}"))
}

fn validate_name(raw: &str) -> Result<String, String> {
    let name = raw.trim().to_string();
    if name.is_empty() {
        return Err("Enter a name for the search engine.".to_string());
    }
    Ok(name)
}

fn validate_url(raw: &str) -> Result<String, String> {
    let url = raw.trim().to_string();
    if !url.contains("{searchTerms}") {
        return Err("The URL must contain {searchTerms}.".to_string());
    }
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("The URL must start with https:// or http://.".to_string());
    }
    Ok(url)
}

#[tauri::command]
pub fn bangs_status(profile_dir: Option<String>) -> Result<BangsStatus, String> {
    let root = chrome_root()?;
    let selected = profile::select_checked(&root, profile_dir.as_deref())?;
    status_at_for(&root, &config_dir()?, &selected)
}

#[tauri::command]
pub fn bangs_add_custom(
    short_name: String,
    name: String,
    url: String,
    profile_dir: Option<String>,
) -> Result<BangsStatus, String> {
    let keyword = normalize_keyword(&short_name)?;
    let name = validate_name(&name)?;
    let url = validate_url(&url)?;

    let config = config_dir()?;
    let existing = all_bangs(&config)?;
    if let Some(existing) = existing.iter().find(|item| item.keyword == keyword) {
        return Err(format!("“{}” is already in the list.", existing.keyword));
    }
    let mut custom = load_custom(&config)?;
    custom.push(CustomBang {
        id: new_custom_id()?,
        keyword,
        name,
        url,
    });
    save_custom(&config, &custom)?;

    let root = chrome_root()?;
    let selected = profile::select_checked(&root, profile_dir.as_deref())?;
    status_at_for(&root, &config, &selected)
}

#[tauri::command]
pub fn bangs_apply(ids: Vec<String>, profile_dir: Option<String>) -> Result<BangsStatus, String> {
    let root = chrome_root()?;
    let selected = profile::select_checked(&root, profile_dir.as_deref())?;
    apply_at_for(&root, &config_dir()?, &selected, &ids)
}

#[tauri::command]
pub fn bangs_reset(profile_dir: Option<String>) -> Result<BangsStatus, String> {
    let root = chrome_root()?;
    let selected = profile::select_checked(&root, profile_dir.as_deref())?;
    reset_at_for(&root, &config_dir()?, &selected)
}

fn sync_edited_row(
    root: &Path,
    config: &Path,
    selected: &profile::ActiveProfile,
    old_keyword: &str,
    new: &BangDef,
) -> Result<(), String> {
    crate::chrome::ensure_chrome_closed()?;
    let db = web_data_path_for(root, selected)?;
    if !db.is_file() {
        return Err("Chrome's Web Data database was not found; refusing to edit a bang.".to_string());
    }
    let mut managed = load_managed(config, selected)?;
    let Some(entry) = managed
        .rows
        .iter()
        .find(|entry| entry.keyword == old_keyword)
        .cloned()
    else {
        // The configuration edit still applies to a bang that has not been
        // applied; there is no Chrome row to update in that case.
        return Ok(());
    };

    let before = read_keywords(&db)?;
    if !before
        .iter()
        .any(|row| row.id == entry.id && row.keyword == entry.keyword && row.is_chromify_owned())
    {
        return Err(format!(
            "The managed Chrome row for {old_keyword} was not found; refusing to report an edit."
        ));
    }
    let stamp = now_filetime();
    run_sql(
        &db,
        &format!(
            "BEGIN;\nUPDATE keywords SET keyword={}, short_name={}, url={}, last_modified={} WHERE id={} AND keyword={} AND originating_url={};\nCOMMIT;\n",
            sql_text(&new.keyword),
            sql_text(&new.name),
            sql_text(&new.url),
            stamp,
            entry.id,
            sql_text(&entry.keyword),
            sql_text(ORIGIN_URL)
        ),
    )?;
    let after = read_keywords(&db)?;
    if !after.iter().any(|row| {
        row.id == entry.id && row.keyword == new.keyword && row.is_chromify_owned()
    }) {
        return Err(format!(
            "Chrome did not apply the edit for {old_keyword}; refusing to report success."
        ));
    }
    if let Some(managed_entry) = managed
        .rows
        .iter_mut()
        .find(|managed_entry| managed_entry.keyword == old_keyword)
    {
        managed_entry.keyword = new.keyword.clone();
    }
    save_managed(config, selected, &managed)
}

fn remove_managed_row(
    root: &Path,
    config: &Path,
    selected: &profile::ActiveProfile,
    keyword: &str,
) -> Result<(), String> {
    crate::chrome::ensure_chrome_closed()?;
    let db = web_data_path_for(root, selected)?;
    if !db.is_file() {
        return Err("Chrome's Web Data database was not found; refusing to delete a bang.".to_string());
    }
    let mut managed = load_managed(config, selected)?;
    let Some(index) = managed.rows.iter().position(|entry| entry.keyword == keyword) else {
        // Deleting an unapplied custom bang only changes the configuration.
        return Ok(());
    };
    let entry = managed.rows[index].clone();
    let before = read_keywords(&db)?;
    if !before
        .iter()
        .any(|row| row.id == entry.id && row.keyword == entry.keyword && row.is_chromify_owned())
    {
        return Err(format!(
            "The managed Chrome row for {keyword} was not found; refusing to report a delete."
        ));
    }
    run_sql(
        &db,
        &format!(
            "BEGIN;\nDELETE FROM keywords WHERE id={} AND keyword={} AND originating_url={};\nCOMMIT;\n",
            entry.id,
            sql_text(&entry.keyword),
            sql_text(ORIGIN_URL)
        ),
    )?;
    let after = read_keywords(&db)?;
    if after
        .iter()
        .any(|row| row.id == entry.id && row.keyword == entry.keyword && row.is_chromify_owned())
    {
        return Err(format!(
            "Chrome did not delete the managed row for {keyword}; refusing to report success."
        ));
    }
    managed.rows.remove(index);
    save_managed(config, selected, &managed)
}

fn edit_at(
    root: &Path,
    config: &Path,
    selected: &profile::ActiveProfile,
    id: &str,
    short_name: &str,
    name: &str,
    url: &str,
) -> Result<BangsStatus, String> {
    let keyword = normalize_keyword(short_name)?;
    let name = validate_name(name)?;
    let url = validate_url(url)?;
    crate::chrome::ensure_chrome_closed()?;

    let bangs = all_bangs(config)?;
    let target = bangs
        .iter()
        .find(|bang| bang.id == id)
        .cloned()
        .ok_or_else(|| format!("Unknown bang: {id}"))?;

    if let Some(conflict) = bangs
        .iter()
        .find(|bang| bang.id != id && bang.keyword == keyword)
    {
        return Err(format!(
            "“{keyword}” is already used by “{}”.",
            conflict.name
        ));
    }

    if target.builtin {
        let mut overrides = load_overrides(config)?;
        let edited = BangOverride {
            id: id.to_string(),
            keyword: keyword.clone(),
            name: name.clone(),
            url: url.clone(),
        };
        match overrides.iter_mut().find(|entry| entry.id == id) {
            Some(entry) => *entry = edited,
            None => overrides.push(edited),
        }
        save_overrides(config, &overrides)?;
    } else {
        let mut custom = load_custom(config)?;
        let entry = custom
            .iter_mut()
            .find(|entry| entry.id == id)
            .ok_or_else(|| format!("Unknown custom bang: {id}"))?;
        entry.keyword = keyword.clone();
        entry.name = name.clone();
        entry.url = url.clone();
        save_custom(config, &custom)?;
    }

    state::update_bangs_with(config, &selected.dir, |snapshot| {
        if let Some(entry) = snapshot.iter_mut().find(|entry| entry.id == id) {
            entry.keyword = keyword.clone();
            entry.name = name.clone();
            entry.url = url.clone();
        }
    })?;

    sync_edited_row(
        root,
        config,
        selected,
        &target.keyword,
        &BangDef {
            id: id.to_string(),
            keyword,
            name,
            url,
            builtin: target.builtin,
        },
    )?;

    status_at_for(root, config, selected)
}

fn delete_custom_at(
    root: &Path,
    config: &Path,
    selected: &profile::ActiveProfile,
    id: &str,
) -> Result<BangsStatus, String> {
    crate::chrome::ensure_chrome_closed()?;
    let mut custom = load_custom(config)?;
    let index = custom
        .iter()
        .position(|entry| entry.id == id)
        .ok_or_else(|| "Only custom bangs can be deleted.".to_string())?;
    let removed = custom.remove(index);
    save_custom(config, &custom)?;

    state::update_bangs_with(config, &selected.dir, |snapshot| {
        snapshot.retain(|entry| entry.id != id);
    })?;

    remove_managed_row(root, config, selected, &removed.keyword)?;
    status_at_for(root, config, selected)
}

fn export_at(
    root: &Path,
    config: &Path,
    selected: &profile::ActiveProfile,
) -> Result<String, String> {
    let status = status_at_for(root, config, selected)?;
    let bangs: Vec<BundleBang> = status
        .bangs
        .into_iter()
        .filter(|bang| bang.selected || !bang.builtin)
        .map(|bang| BundleBang {
            id: Some(bang.id),
            keyword: bang.keyword,
            name: bang.name,
            url: bang.url,
        })
        .collect();

    serde_json::to_string_pretty(&BangBundle {
        format: EXPORT_FORMAT.to_string(),
        version: EXPORT_VERSION,
        bangs,
    })
    .map_err(|error| format!("Could not encode the bang export: {error}"))
}

fn import_at(
    root: &Path,
    config: &Path,
    selected: &profile::ActiveProfile,
    raw: &str,
) -> Result<BangsStatus, String> {
    let bundle: BangBundle = serde_json::from_str(raw)
        .map_err(|error| format!("The bang file is not valid JSON: {error}"))?;
    if bundle.format != EXPORT_FORMAT {
        return Err("Unsupported bang file format.".to_string());
    }
    if bundle.version != EXPORT_VERSION {
        return Err(format!(
            "Unsupported bang file version: {}.",
            bundle.version
        ));
    }

    let mut overrides = load_overrides(config)?;
    let mut custom = load_custom(config)?;
    let mut seen: Vec<String> = Vec::new();
    let mut seen_ids: Vec<String> = Vec::new();

    for entry in bundle.bangs {
        let keyword = normalize_keyword(&entry.keyword)?;
        let name = validate_name(&entry.name)?;
        let url = validate_url(&entry.url)?;
        if seen.iter().any(|existing| existing == &keyword) {
            return Err(format!("The bang file contains “{keyword}” twice."));
        }
        seen.push(keyword.clone());
        let id = entry.id.unwrap_or_default();
        if !id.is_empty() {
            if seen_ids.iter().any(|existing| existing == &id) {
                return Err(format!("The bang file contains ID {id} more than once."));
            }
            seen_ids.push(id.clone());
        }
        let builtin = BUILTINS.iter().any(|item| item.id == id);

        if builtin {
            let edited = BangOverride {
                id: id.clone(),
                keyword,
                name,
                url,
            };
            match overrides.iter_mut().find(|item| item.id == id) {
                Some(existing) => *existing = edited,
                None => overrides.push(edited),
            }
            continue;
        }

        let index = custom
            .iter()
            .position(|item| !id.is_empty() && item.id == id)
            .or_else(|| custom.iter().position(|item| item.keyword == keyword));
        match index {
            Some(index) => {
                custom[index].keyword = keyword;
                custom[index].name = name;
                custom[index].url = url;
            }
            None => {
                let id = if id.is_empty() {
                    new_custom_id()?
                } else {
                    id
                };
                custom.push(CustomBang {
                    id,
                    keyword,
                    name,
                    url,
                });
            }
        }
    }

    let composed = compose(&overrides, &custom);
    if let Some(keyword) = duplicate_keyword(&composed) {
        return Err(format!("The bang file contains “{keyword}” twice."));
    }

    save_overrides(config, &overrides)?;
    save_custom(config, &custom)?;

    state::update_bangs_with(config, &selected.dir, |snapshot| {
        for entry in snapshot.iter_mut() {
            if let Some(imported) = composed.iter().find(|bang| bang.id == entry.id) {
                entry.keyword = imported.keyword.clone();
                entry.name = imported.name.clone();
                entry.url = imported.url.clone();
            }
        }
    })?;

    status_at_for(root, config, selected)
}

#[tauri::command]
pub fn bangs_edit(
    id: String,
    short_name: String,
    name: String,
    url: String,
    profile_dir: Option<String>,
) -> Result<BangsStatus, String> {
    let root = chrome_root()?;
    let selected = profile::select_checked(&root, profile_dir.as_deref())?;
    edit_at(
        &root,
        &config_dir()?,
        &selected,
        &id,
        &short_name,
        &name,
        &url,
    )
}

#[tauri::command]
pub fn bangs_delete_custom(
    id: String,
    profile_dir: Option<String>,
) -> Result<BangsStatus, String> {
    let root = chrome_root()?;
    let selected = profile::select_checked(&root, profile_dir.as_deref())?;
    delete_custom_at(&root, &config_dir()?, &selected, &id)
}

#[tauri::command]
pub fn bangs_export(profile_dir: Option<String>) -> Result<String, String> {
    let root = chrome_root()?;
    let selected = profile::select_checked(&root, profile_dir.as_deref())?;
    export_at(&root, &config_dir()?, &selected)
}

#[tauri::command]
pub fn bangs_import(json: String, profile_dir: Option<String>) -> Result<BangsStatus, String> {
    let root = chrome_root()?;
    let selected = profile::select_checked(&root, profile_dir.as_deref())?;
    import_at(&root, &config_dir()?, &selected, &json)
}

/// Inserts the snapshot bangs that are missing from Chrome's database. Runs
/// only after Chrome is closed, so it writes to the real Web Data directly.
fn restore_rows_at_for(
    root: &Path,
    config: &Path,
    selected: &profile::ActiveProfile,
    missing: &[SnapshotBang],
) -> Result<usize, String> {
    restore_rows_at_for_checked(root, config, selected, missing, crate::chrome::try_is_running)
}

fn restore_rows_at_for_checked<FR>(
    root: &Path,
    config: &Path,
    selected: &profile::ActiveProfile,
    missing: &[SnapshotBang],
    is_running: FR,
) -> Result<usize, String>
where
    FR: FnOnce() -> Result<bool, String>,
{
    crate::chrome::ensure_chrome_closed_with(is_running)?;
    if missing.is_empty() {
        return Ok(0);
    }
    let db = web_data_path_for(root, selected)?;
    if !db.is_file() {
        return Err("Chrome's Web Data database was not found.".to_string());
    }
    ensure_backup_for(root, config, selected)?;
    let existing = read_keywords(&db)?;
    let mut managed = load_managed(config, selected)?;
    let stamp = now_filetime();

    let mut statements = String::from("BEGIN;\n");
    let mut inserted = Vec::new();
    for bang in missing {
        if existing.iter().any(|row| row.keyword == bang.keyword) {
            continue;
        }
        statements.push_str(&format!(
            "INSERT INTO keywords (short_name, keyword, favicon_url, url, originating_url, safe_for_autoreplace, created_by_policy, is_active, last_modified, date_created, sync_guid) VALUES ({}, {}, '', {}, {}, 0, 0, 1, {}, {}, {});\n",
            sql_text(&bang.name),
            sql_text(&bang.keyword),
            sql_text(&bang.url),
            sql_text(ORIGIN_URL),
            stamp,
            stamp,
            sql_text(&new_sync_guid()?)
        ));
        inserted.push(bang.keyword.clone());
    }
    statements.push_str("COMMIT;\n");
    run_sql(&db, &statements)?;

    let after = read_keywords(&db)?;
    managed
        .rows
        .retain(|entry| after.iter().any(|row| row_matches_managed(row, entry)));
    for keyword in &inserted {
        let row = after
            .iter()
            .find(|row| &row.keyword == keyword && row.is_chromify_owned())
            .ok_or_else(|| {
                format!("Chrome did not restore {keyword}; refusing to report success.")
            })?;
        managed.rows.retain(|entry| entry.keyword != *keyword);
        managed.rows.push(ManagedRow {
            id: row.id,
            keyword: keyword.clone(),
        });
    }
    save_managed(config, selected, &managed)?;
    Ok(inserted.len())
}

/// Quits Chrome if needed, waits without ever sending SIGKILL, then restores
/// the missing bangs and reopens Chrome when it was running before.
fn restore_missing_with_timeout_for<FR, FQ, FO>(
    root: &Path,
    config: &Path,
    selected: &profile::ActiveProfile,
    timeout: Duration,
    is_running: FR,
    quit: FQ,
    open: FO,
) -> Result<RestoreOutcome, String>
where
    FR: Fn() -> Result<bool, String>,
    FQ: Fn() -> Result<(), String>,
    FO: Fn() -> Result<(), String>,
{
    let was_running = is_running()?;
    if was_running {
        quit()?;
        crate::chrome::wait_until_closed_checked(timeout, &is_running)?;
    }

    let missing = missing_at_for(root, config, selected)?;
    let restored = restore_rows_at_for_checked(
        root,
        config,
        selected,
        &missing,
        || is_running(),
    )?;
    state::clear_sync_state(config)?;

    if was_running {
        open()?;
    }
    Ok(RestoreOutcome {
        restored,
        relaunched: was_running,
    })
}

#[cfg(test)]
fn restore_missing_with_timeout<FR, FQ, FO>(
    root: &Path,
    config: &Path,
    timeout: Duration,
    is_running: FR,
    quit: FQ,
    open: FO,
) -> Result<RestoreOutcome, String>
where
    FR: Fn() -> Result<bool, String>,
    FQ: Fn() -> Result<(), String>,
    FO: Fn() -> Result<(), String>,
{
    let selected = profile::try_active_profile(root)?;
    restore_missing_with_timeout_for(
        root,
        config,
        &selected,
        timeout,
        is_running,
        quit,
        open,
    )
}

fn restore_missing_for(
    root: &Path,
    config: &Path,
    selected: &profile::ActiveProfile,
) -> Result<RestoreOutcome, String> {
    restore_missing_with_timeout_for(
        root,
        config,
        selected,
        Duration::from_secs(10),
        crate::chrome::try_is_running,
        crate::chrome::quit,
        crate::chrome::open,
    )
}

#[tauri::command]
pub fn bangs_restore_missing(profile_dir: Option<String>) -> Result<BangsStatus, String> {
    let root = chrome_root()?;
    let config = config_dir()?;
    let selected = profile::select_checked(&root, profile_dir.as_deref())?;
    restore_missing_for(&root, &config, &selected)?;
    status_at_for(&root, &config, &selected)
}

/// Missing snapshot bangs, read through a temporary copy of `Web Data`.
pub fn missing_bangs() -> Result<Vec<SnapshotBang>, String> {
    missing_at(&chrome_root()?, &config_dir()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCHEMA: &str = "CREATE TABLE keywords (id INTEGER PRIMARY KEY, short_name VARCHAR NOT NULL, keyword VARCHAR NOT NULL, favicon_url VARCHAR NOT NULL, url VARCHAR NOT NULL, safe_for_autoreplace INTEGER, originating_url VARCHAR, date_created INTEGER DEFAULT 0, usage_count INTEGER DEFAULT 0, input_encodings VARCHAR, suggest_url VARCHAR, prepopulate_id INTEGER DEFAULT 0, created_by_policy INTEGER DEFAULT 0, last_modified INTEGER DEFAULT 0, sync_guid VARCHAR, alternate_urls VARCHAR, image_url VARCHAR, search_url_post_params VARCHAR, suggest_url_post_params VARCHAR, image_url_post_params VARCHAR, new_tab_url VARCHAR, last_visited INTEGER DEFAULT 0, created_from_play_api INTEGER DEFAULT 0, is_active INTEGER DEFAULT 0, starter_pack_id INTEGER DEFAULT 0, enforced_by_policy INTEGER DEFAULT 0, featured_by_policy INTEGER DEFAULT 0, url_hash BLOB);";

    fn temp_dirs(name: &str) -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!(
            "chromify-bangs-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let root = base.join("chrome");
        let config = base.join("config");
        fs::create_dir_all(root.join("Default")).unwrap();
        fs::create_dir_all(&config).unwrap();
        let db = web_data_path(&root);
        run_sql(&db, SCHEMA).unwrap();
        run_sql(
            &db,
            "INSERT INTO keywords (short_name, keyword, favicon_url, url, safe_for_autoreplace, is_active) VALUES ('Google', 'google.com', '', 'https://www.google.com/search?q={searchTerms}', 0, 1);",
        )
        .unwrap();
        (root, config)
    }

    fn keywords(root: &Path) -> Vec<String> {
        read_keywords(&web_data_path(root))
            .unwrap()
            .into_iter()
            .map(|row| row.keyword)
            .collect()
    }

    #[test]
    fn builtins_are_40_unique_bangs_with_search_terms() {
        assert_eq!(BUILTINS.len(), 40);
        let mut ids: Vec<&str> = BUILTINS.iter().map(|item| item.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), BUILTINS.len());
        let mut keywords: Vec<&str> = BUILTINS.iter().map(|item| item.keyword).collect();
        keywords.sort_unstable();
        keywords.dedup();
        assert_eq!(keywords.len(), BUILTINS.len());
        for item in BUILTINS {
            assert!(item.keyword.starts_with('!'));
            assert!(item.url.contains("{searchTerms}"), "{} lacks a placeholder", item.id);
        }
    }

    #[test]
    fn apply_inserts_selected_and_keeps_existing_rows() {
        let _chrome_closed = crate::chrome::ChromeClosedGuard::new();
        let (root, config) = temp_dirs("apply");
        let before = keywords(&root);

        let status = apply_at(&root, &config, &["yt".to_string(), "gh".to_string()]).unwrap();
        let after = keywords(&root);

        assert!(after.contains(&"!yt".to_string()));
        assert!(after.contains(&"!gh".to_string()));
        for keyword in before {
            assert!(after.contains(&keyword), "existing {keyword} was removed");
        }
        let yt = status.bangs.iter().find(|bang| bang.id == "yt").unwrap();
        assert!(yt.selected);
        assert_eq!(status.managed_count, 2);
    }

    #[test]
    fn inserted_rows_match_the_chrome_158_schema() {
        let _chrome_closed = crate::chrome::ChromeClosedGuard::new();
        let (root, config) = temp_dirs("schema");
        apply_at(&root, &config, &["yt".to_string()]).unwrap();

        let raw = run_sql(
            &web_data_path(&root),
            "SELECT keyword, short_name, url, is_active, safe_for_autoreplace, originating_url, sync_guid FROM keywords WHERE keyword='!yt';",
        )
        .unwrap();
        let rows: Vec<serde_json::Value> = serde_json::from_str(raw.trim()).unwrap();
        assert_eq!(rows.len(), 1);
        let row = &rows[0];

        assert_eq!(row["keyword"], "!yt");
        assert_eq!(row["short_name"], "YouTube");
        assert_eq!(row["url"], "https://www.youtube.com/results?search_query={searchTerms}");
        assert_eq!(row["is_active"], 1);
        assert_eq!(row["safe_for_autoreplace"], 0);
        assert_eq!(row["originating_url"], ORIGIN_URL);

        let guid = row["sync_guid"].as_str().unwrap();
        assert_eq!(guid.len(), 36, "sync_guid must look like a UUID");
        assert_eq!(guid.as_bytes()[8], b'-');
        assert_eq!(guid.as_bytes()[13], b'-');
        assert_eq!(guid.as_bytes()[18], b'-');
        assert_eq!(guid.as_bytes()[23], b'-');
        assert_eq!(guid.as_bytes()[14], b'4', "UUID version 4");
        assert!(matches!(guid.as_bytes()[19], b'8' | b'9' | b'a' | b'b'));

        let _ = fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn reapply_updates_without_duplicating() {
        let _chrome_closed = crate::chrome::ChromeClosedGuard::new();
        let (root, config) = temp_dirs("reapply");
        apply_at(&root, &config, &["yt".to_string()]).unwrap();
        let count_after_first = keywords(&root).iter().filter(|k| *k == "!yt").count();
        apply_at(&root, &config, &["yt".to_string(), "gh".to_string()]).unwrap();
        let count_after_second = keywords(&root).iter().filter(|k| *k == "!yt").count();
        assert_eq!(count_after_first, 1);
        assert_eq!(count_after_second, 1);
    }

    #[test]
    fn unselecting_removes_only_chromify_rows() {
        let _chrome_closed = crate::chrome::ChromeClosedGuard::new();
        let (root, config) = temp_dirs("unselect");
        apply_at(&root, &config, &["yt".to_string(), "gh".to_string()]).unwrap();
        let status = apply_at(&root, &config, &["yt".to_string()]).unwrap();
        let after = keywords(&root);
        assert!(after.contains(&"!yt".to_string()));
        assert!(!after.contains(&"!gh".to_string()));
        assert!(after.contains(&"google.com".to_string()));
        assert_eq!(status.managed_count, 1);
    }

    #[test]
    fn reset_deletes_only_managed_rows() {
        let _chrome_closed = crate::chrome::ChromeClosedGuard::new();
        let (root, config) = temp_dirs("reset");
        apply_at(&root, &config, &["yt".to_string()]).unwrap();
        // A user-made keyword that looks like ours must survive reset.
        run_sql(
            &web_data_path(&root),
            "INSERT INTO keywords (short_name, keyword, favicon_url, url, safe_for_autoreplace, is_active, sync_guid) VALUES ('Mine', '!mine', '', 'https://example.com/?q={searchTerms}', 0, 1, 'user-guid');",
        )
        .unwrap();

        let status = reset_at(&root, &config).unwrap();
        let after = keywords(&root);
        assert!(!after.contains(&"!yt".to_string()));
        assert!(after.contains(&"!mine".to_string()));
        assert!(after.contains(&"google.com".to_string()));
        assert_eq!(status.managed_count, 0);
    }

    #[test]
    fn custom_bang_is_listed_and_can_be_applied() {
        let _chrome_closed = crate::chrome::ChromeClosedGuard::new();
        let (root, config) = temp_dirs("custom");
        save_custom(
            &config,
            &[CustomBang {
                id: "custom-1".to_string(),
                keyword: "!wiki".to_string(),
                name: "My Wiki".to_string(),
                url: "https://wiki.example/?q={searchTerms}".to_string(),
            }],
        )
        .unwrap();

        let status = status_at(&root, &config).unwrap();
        assert!(status.bangs.iter().any(|bang| bang.id == "custom-1" && !bang.builtin));

        apply_at(&root, &config, &["custom-1".to_string()]).unwrap();
        assert!(keywords(&root).contains(&"!wiki".to_string()));
    }

    #[test]
    fn keyword_normalization_adds_a_bang_prefix() {
        assert_eq!(normalize_keyword("abc").unwrap(), "!abc");
        assert_eq!(normalize_keyword("!abc").unwrap(), "!abc");
        assert!(normalize_keyword("   ").is_err());
        assert!(normalize_keyword("a b").is_err());
    }

    #[test]
    fn builtin_bang_can_be_rekeyed_and_renamed_without_losing_defaults() {
        let _chrome_closed = crate::chrome::ChromeClosedGuard::new();
        let (root, config) = temp_dirs("edit-builtin");
        let selected = profile::try_active_profile(&root).unwrap();

        let status = edit_at(
            &root,
            &config,
            &selected,
            "ya",
            "y",
            "Яндекс поиск",
            "https://yandex.ru/search/?text={searchTerms}",
        )
        .expect("edit");
        let ya = status.bangs.iter().find(|bang| bang.id == "ya").unwrap();
        assert_eq!(ya.keyword, "!y");
        assert_eq!(ya.name, "Яндекс поиск");
        assert!(ya.builtin);
        assert!(!status.bangs.iter().any(|bang| bang.keyword == "!ya"));

        // The override persists and applying uses the edited keyword.
        let reloaded = all_bangs(&config).unwrap();
        assert_eq!(
            reloaded.iter().find(|bang| bang.id == "ya").unwrap().keyword,
            "!y"
        );
        apply_at(&root, &config, &["ya".to_string()]).unwrap();
        let after = keywords(&root);
        assert!(after.contains(&"!y".to_string()));
        assert!(!after.contains(&"!ya".to_string()));

        // Unedited built-ins keep their hard-coded defaults.
        assert!(all_bangs(&config)
            .unwrap()
            .iter()
            .any(|bang| bang.id == "g" && bang.keyword == "!g"));

        let _ = fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn editing_rejects_a_duplicate_keyword_and_invalid_fields() {
        let _chrome_closed = crate::chrome::ChromeClosedGuard::new();
        let (root, config) = temp_dirs("edit-conflict");
        let selected = profile::try_active_profile(&root).unwrap();

        let duplicate = edit_at(
            &root,
            &config,
            &selected,
            "ya",
            "!g",
            "Яндекс",
            "https://yandex.ru/search/?text={searchTerms}",
        );
        assert!(duplicate.unwrap_err().contains("already used"));

        assert!(edit_at(
            &root,
            &config,
            &selected,
            "ya",
            "!y",
            "",
            "https://yandex.ru/search/?text={searchTerms}"
        )
        .is_err());
        assert!(edit_at(
            &root,
            &config,
            &selected,
            "ya",
            "!y",
            "Яндекс",
            "https://yandex.ru/search/"
        )
        .is_err());
        assert!(edit_at(
            &root,
            &config,
            &selected,
            "missing",
            "!x",
            "X",
            "https://example.com/?q={searchTerms}"
        )
        .is_err());

        let _ = fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn custom_bang_can_be_edited_and_deleted_with_snapshot_updates() {
        let _chrome_closed = crate::chrome::ChromeClosedGuard::new();
        let (root, config) = temp_dirs("custom-edit");
        let selected = profile::try_active_profile(&root).unwrap();
        save_custom(
            &config,
            &[CustomBang {
                id: "custom-1".to_string(),
                keyword: "!wiki".to_string(),
                name: "My Wiki".to_string(),
                url: "https://wiki.example/?q={searchTerms}".to_string(),
            }],
        )
        .unwrap();
        apply_at(&root, &config, &["custom-1".to_string()]).unwrap();

        let status = edit_at(
            &root,
            &config,
            &selected,
            "custom-1",
            "!w2",
            "Wiki",
            "https://wiki.example/search?q={searchTerms}",
        )
        .expect("edit custom");
        let custom = status.bangs.iter().find(|bang| bang.id == "custom-1").unwrap();
        assert_eq!(custom.keyword, "!w2");
        assert!(!custom.builtin);
        assert_eq!(
            state::load(&config)
                .bangs
                .iter()
                .find(|bang| bang.id == "custom-1")
                .unwrap()
                .keyword,
            "!w2"
        );

        let status = delete_custom_at(&root, &config, &selected, "custom-1").unwrap();
        assert!(!status.bangs.iter().any(|bang| bang.id == "custom-1"));
        assert!(state::load(&config).bangs.is_empty());
        assert!(delete_custom_at(&root, &config, &selected, "custom-1").is_err());
        assert!(delete_custom_at(&root, &config, &selected, "yt").is_err());

        let _ = fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn export_contains_selected_and_custom_bangs_and_round_trips() {
        let _chrome_closed = crate::chrome::ChromeClosedGuard::new();
        let (root, config) = temp_dirs("export");
        let selected = profile::try_active_profile(&root).unwrap();
        save_custom(
            &config,
            &[CustomBang {
                id: "custom-1".to_string(),
                keyword: "!mine".to_string(),
                name: "Mine".to_string(),
                url: "https://mine.example/?q={searchTerms}".to_string(),
            }],
        )
        .unwrap();
        apply_at(
            &root,
            &config,
            &["yt".to_string(), "custom-1".to_string()],
        )
        .unwrap();

        let export = export_at(&root, &config, &selected).expect("export");
        let value: serde_json::Value = serde_json::from_str(&export).unwrap();
        assert_eq!(value["format"], EXPORT_FORMAT);
        assert_eq!(value["version"], EXPORT_VERSION);
        let exported: Vec<&str> = value["bangs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|bang| bang["keyword"].as_str().unwrap())
            .collect();
        assert!(exported.contains(&"!yt"));
        assert!(exported.contains(&"!mine"));
        assert!(!exported.contains(&"!gh"), "unselected bangs are not exported");

        // Change the selection, then import the original set back.
        edit_at(
            &root,
            &config,
            &selected,
            "yt",
            "!tube",
            "YouTube",
            "https://www.youtube.com/results?search_query={searchTerms}",
        )
        .unwrap();
        let status = import_at(&root, &config, &selected, &export).expect("import");
        assert_eq!(
            status.bangs.iter().find(|bang| bang.id == "yt").unwrap().keyword,
            "!yt"
        );
        assert!(status.bangs.iter().any(|bang| bang.id == "custom-1"));

        let _ = fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn import_validates_format_version_urls_and_duplicates() {
        let _chrome_closed = crate::chrome::ChromeClosedGuard::new();
        let (root, config) = temp_dirs("import-validation");
        let selected = profile::try_active_profile(&root).unwrap();
        let wrap = |bangs: serde_json::Value| {
            serde_json::json!({
                "format": EXPORT_FORMAT,
                "version": EXPORT_VERSION,
                "bangs": bangs
            })
            .to_string()
        };

        assert!(import_at(&root, &config, &selected, "not json").is_err());
        assert!(import_at(
            &root,
            &config,
            &selected,
            &serde_json::json!({"format": "other", "version": 1, "bangs": []}).to_string()
        )
        .is_err());
        assert!(import_at(
            &root,
            &config,
            &selected,
            &serde_json::json!({"format": EXPORT_FORMAT, "version": 9, "bangs": []}).to_string()
        )
        .is_err());
        assert!(import_at(
            &root,
            &config,
            &selected,
            &wrap(serde_json::json!([
                {"keyword": "!x", "name": "X", "url": "https://example.com/?q=no-placeholder"}
            ]))
        )
        .is_err());
        assert!(import_at(
            &root,
            &config,
            &selected,
            &wrap(serde_json::json!([
                {"keyword": "!x", "name": "X", "url": "ftp://example.com/?q={searchTerms}"}
            ]))
        )
        .is_err());
        assert!(import_at(
            &root,
            &config,
            &selected,
            &wrap(serde_json::json!([
                {"keyword": "!x", "name": "X", "url": "https://example.com/?q={searchTerms}"},
                {"keyword": "!x", "name": "Y", "url": "https://example.org/?q={searchTerms}"}
            ]))
        )
        .is_err());

        // A valid file imports a custom bang and overrides a built-in.
        let status = import_at(
            &root,
            &config,
            &selected,
            &wrap(serde_json::json!([
                {"id": "yt", "keyword": "!tube", "name": "Tube", "url": "https://www.youtube.com/results?search_query={searchTerms}"},
                {"id": null, "keyword": "!mine", "name": "Mine", "url": "https://mine.example/?q={searchTerms}"}
            ])),
        )
        .expect("valid import");
        assert_eq!(
            status.bangs.iter().find(|bang| bang.id == "yt").unwrap().keyword,
            "!tube"
        );
        assert!(status
            .bangs
            .iter()
            .any(|bang| !bang.builtin && bang.keyword == "!mine"));

        let _ = fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn selected_profile_receives_bangs_instead_of_the_active_one() {
        let _chrome_closed = crate::chrome::ChromeClosedGuard::new();
        let (root, config) = temp_dirs("profile-select");
        fs::create_dir_all(root.join("Profile 1")).unwrap();
        let profile_db = web_data_path_for(
            &root,
            &profile::ActiveProfile {
                dir: "Profile 1".to_string(),
                name: "Работа".to_string(),
            },
        )
        .unwrap();
        run_sql(&profile_db, SCHEMA).unwrap();
        fs::write(
            root.join("Local State"),
            serde_json::json!({
                "profile": {
                    "last_used": "Default",
                    "info_cache": {
                        "Default": { "name": "Main" },
                        "Profile 1": { "name": "Работа" }
                    }
                }
            })
            .to_string(),
        )
        .unwrap();

        let selected = profile::select_checked(&root, Some("Profile 1")).unwrap();
        assert_eq!(selected.dir, "Profile 1");
        let status = apply_at_for(&root, &config, &selected, &["yt".to_string()]).unwrap();
        assert_eq!(status.profile_name, "Работа");

        let selected_keywords: Vec<String> = read_keywords(&profile_db)
            .unwrap()
            .into_iter()
            .map(|row| row.keyword)
            .collect();
        assert!(selected_keywords.contains(&"!yt".to_string()));
        assert!(!keywords(&root).contains(&"!yt".to_string()));

        let _ = fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn unreadable_or_missing_web_data_returns_an_explicit_error() {
        let _chrome_closed = crate::chrome::ChromeClosedGuard::new();
        let (root, config) = temp_dirs("unreadable");
        let db = web_data_path(&root);
        state::update_bangs(
            &config,
            vec![SnapshotBang {
                id: "yt".to_string(),
                keyword: "!yt".to_string(),
                name: "YouTube".to_string(),
                url: "https://www.youtube.com/results?search_query={searchTerms}".to_string(),
                builtin: true,
            }],
        )
        .unwrap();

        fs::write(&db, b"this is not a sqlite database").unwrap();
        let corrupt = status_at(&root, &config);
        assert!(corrupt.is_err(), "a corrupt database must not look like 0 keywords");
        assert!(apply_at(&root, &config, &["yt".to_string()]).is_err());
        assert!(missing_at(&root, &config).is_err());

        fs::remove_file(&db).unwrap();
        let missing = status_at(&root, &config);
        assert!(missing.is_err(), "a missing database must not look like 0 keywords");
        let message = missing.unwrap_err();
        assert!(message.contains("not found"), "unexpected error: {message}");

        let _ = fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn status_marks_pre_existing_user_keywords_as_selected() {
        let _chrome_closed = crate::chrome::ChromeClosedGuard::new();
        let (root, config) = temp_dirs("preexisting");
        run_sql(
            &web_data_path(&root),
            "INSERT INTO keywords (short_name, keyword, favicon_url, url, safe_for_autoreplace, is_active) VALUES ('Mine YT', '!yt', '', 'https://example.com/?q={searchTerms}', 0, 1);",
        )
        .unwrap();
        let status = status_at(&root, &config).unwrap();
        let yt = status.bangs.iter().find(|bang| bang.id == "yt").unwrap();
        assert!(yt.selected);
    }

    #[test]
    fn missing_bangs_are_detected_and_restored_on_a_copy() {
        let _chrome_closed = crate::chrome::ChromeClosedGuard::new();
        let (root, config) = temp_dirs("restore");
        apply_at(&root, &config, &["yt".to_string(), "gh".to_string()]).unwrap();

        run_sql(&web_data_path(&root), "DELETE FROM keywords WHERE keyword='!yt';").unwrap();
        let missing = missing_at(&root, &config).unwrap();
        assert_eq!(missing.len(), 1);
        assert_eq!(missing[0].keyword, "!yt");

        let outcome = restore_missing_with_timeout(
            &root,
            &config,
            Duration::from_millis(200),
            || Ok(false),
            || Ok(()),
            || Ok(()),
        )
        .expect("restore");
        assert_eq!(outcome.restored, 1);
        assert!(!outcome.relaunched);

        let after = keywords(&root);
        assert!(after.contains(&"!yt".to_string()));
        assert!(after.contains(&"!gh".to_string()));
        assert!(missing_at(&root, &config).unwrap().is_empty());
    }

    #[test]
    fn restore_is_cancelled_when_chrome_does_not_quit() {
        let _chrome_closed = crate::chrome::ChromeClosedGuard::new();
        let (root, config) = temp_dirs("restore-timeout");
        apply_at(&root, &config, &["yt".to_string()]).unwrap();
        run_sql(&web_data_path(&root), "DELETE FROM keywords WHERE keyword='!yt';").unwrap();

        let before = keywords(&root);
        let result = restore_missing_with_timeout(
            &root,
            &config,
            Duration::from_millis(150),
            || Ok(true),
            || Ok(()),
            || Ok(()),
        );
        assert!(result.is_err(), "restore must stop after the timeout");
        assert_eq!(keywords(&root), before, "the database must be untouched");
        assert!(!before.contains(&"!yt".to_string()));
    }

    #[test]
    fn status_reports_missing_count_from_the_snapshot() {
        let _chrome_closed = crate::chrome::ChromeClosedGuard::new();
        let (root, config) = temp_dirs("missing-status");
        apply_at(&root, &config, &["yt".to_string(), "gh".to_string()]).unwrap();
        run_sql(&web_data_path(&root), "DELETE FROM keywords WHERE keyword='!gh';").unwrap();

        let status = status_at(&root, &config).unwrap();
        assert_eq!(status.missing_count, 1);
        assert_eq!(status.missing_keywords, vec!["!gh".to_string()]);
    }

    /// Leaves `!yt` in the copy so it can be inspected in
    /// `chrome://settings/searchEngines`. Run explicitly:
    /// `CHROMIFY_CHROME_ROOT=/tmp/chromify-live-profile \
    ///  CHROMIFY_CONFIG_DIR=/tmp/chromify-live-config \
    ///  cargo test live_apply_bangs_for_inspection -- --ignored --nocapture`
    #[test]
    #[ignore = "leaves a keyword in the Chrome Web Data copy named by CHROMIFY_CHROME_ROOT"]
    fn live_apply_bangs_for_inspection() {
        let status = bangs_apply(vec!["yt".to_string()], None).expect("apply");
        eprintln!(
            "applied !yt to profile {:?}; managed={}",
            status.profile_name, status.managed_count
        );
    }

    /// Live check against a copied Web Data database. Run explicitly:
    /// `CHROMIFY_CHROME_ROOT=/tmp/chromify-test-profile \
    ///  CHROMIFY_CONFIG_DIR=/tmp/chromify-test-config \
    ///  cargo test live_bangs_roundtrip -- --ignored --nocapture`
    #[test]
    #[ignore = "writes to a Chrome Web Data copy; set CHROMIFY_CHROME_ROOT"]
    fn live_bangs_roundtrip() {
        let root = PathBuf::from(
            std::env::var("CHROMIFY_CHROME_ROOT").expect("CHROMIFY_CHROME_ROOT is required"),
        );
        let db = web_data_path(&root);
        assert!(db.is_file(), "Web Data not found at {}", db.display());

        eprintln!("before apply: {:?}", keywords(&root));
        let applied = bangs_apply(vec!["yt".to_string(), "gh".to_string()], None).expect("apply");
        let after = keywords(&root);
        eprintln!("after apply: {:?} (managed {})", after, applied.managed_count);
        assert!(after.contains(&"!yt".to_string()));
        assert!(after.contains(&"!gh".to_string()));

        let reset = bangs_reset(None).expect("reset");
        let cleared = keywords(&root);
        eprintln!("after reset: {:?} (managed {})", cleared, reset.managed_count);
        assert!(!cleared.contains(&"!yt".to_string()));
        assert!(cleared.iter().any(|keyword| keyword == "google.com"));
    }
}

#[cfg(test)]
mod stage1_regression_tests {
    use super::*;

    const SCHEMA: &str = "CREATE TABLE keywords (id INTEGER PRIMARY KEY, short_name VARCHAR NOT NULL, keyword VARCHAR NOT NULL, favicon_url VARCHAR NOT NULL, url VARCHAR NOT NULL, originating_url VARCHAR, safe_for_autoreplace INTEGER, created_by_policy INTEGER, is_active INTEGER, last_modified INTEGER, date_created INTEGER, sync_guid VARCHAR);";

    fn fixture(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!(
            "chromify-stage1-bangs-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let root = base.join("chrome");
        let config = base.join("config");
        for dir in ["Default", "Profile 1"] {
            let profile = root.join(dir);
            fs::create_dir_all(&profile).unwrap();
            run_sql(&profile.join("Web Data"), SCHEMA).unwrap();
        }
        fs::create_dir_all(&config).unwrap();
        run_sql(
            &root.join("Profile 1/Web Data"),
            "INSERT INTO keywords (short_name, keyword, favicon_url, url, originating_url, safe_for_autoreplace, created_by_policy, is_active, last_modified, date_created, sync_guid) VALUES ('User row', '!yt', '', 'https://user.example/?q={searchTerms}', 'chromify://bang', 0, 0, 1, 0, 0, 'user-guid');",
        )
        .unwrap();
        (base, root, config)
    }

    fn selected(dir: &str) -> profile::ActiveProfile {
        profile::ActiveProfile {
            dir: dir.to_string(),
            name: dir.to_string(),
        }
    }

    #[test]
    fn legacy_global_manifest_cannot_overwrite_or_delete_another_profiles_row() {
        let _chrome_closed = crate::chrome::ChromeClosedGuard::new();
        let (base, root, config) = fixture("legacy-manifest");
        fs::write(
            config.join(MANAGED_FILE),
            serde_json::json!({"rows": [{"id": 1, "keyword": "!yt"}]}).to_string(),
        )
        .unwrap();
        let work = selected("Profile 1");
        let db = root.join("Profile 1/Web Data");

        apply_at_for(&root, &config, &work, &["yt".to_string()]).unwrap();
        let raw = run_sql(
            &db,
            "SELECT short_name, url, originating_url FROM keywords WHERE id=1;",
        )
        .unwrap();
        let rows: Vec<serde_json::Value> = serde_json::from_str(raw.trim()).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["short_name"], "User row");
        assert_eq!(rows[0]["url"], "https://user.example/?q={searchTerms}");

        apply_at_for(&root, &config, &work, &[]).unwrap();
        let rows = read_keywords(&db).unwrap();
        assert_eq!(rows.len(), 1, "another profile's manifest deleted this row");
        assert_eq!(rows[0].keyword, "!yt");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn snapshots_missing_and_reset_are_isolated_by_profile() {
        let _chrome_closed = crate::chrome::ChromeClosedGuard::new();
        let (base, root, config) = fixture("profile-snapshots");
        let main = selected("Default");
        let work = selected("Profile 1");
        apply_at_for(
            &root,
            &config,
            &main,
            &["yt".to_string(), "gh".to_string()],
        )
        .unwrap();
        assert_eq!(state::load_bangs(&config, "Default").unwrap().len(), 2);
        assert!(state::load_bangs(&config, "Profile 1").unwrap().is_empty());
        assert!(missing_at_for(&root, &config, &work).unwrap().is_empty());

        apply_at_for(&root, &config, &work, &["gh".to_string()]).unwrap();
        assert_eq!(state::load_bangs(&config, "Default").unwrap().len(), 2);
        assert_eq!(state::load_bangs(&config, "Profile 1").unwrap().len(), 1);
        reset_at_for(&root, &config, &main).unwrap();
        assert_eq!(state::load_bangs(&config, "Profile 1").unwrap().len(), 1);
        assert!(read_keywords(&root.join("Profile 1/Web Data"))
            .unwrap()
            .iter()
            .any(|row| row.keyword == "!gh"));
        let _ = fs::remove_dir_all(base);
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_profile_cannot_apply_through_an_outside_database() {
        use std::os::unix::fs::symlink;

        let _chrome_closed = crate::chrome::ChromeClosedGuard::new();
        let (base, root, config) = fixture("symlink");
        let outside = base.join("outside");
        fs::create_dir_all(&outside).unwrap();
        let outside_db = outside.join("Web Data");
        run_sql(&outside_db, SCHEMA).unwrap();
        let before = fs::read(&outside_db).unwrap();
        fs::remove_dir_all(root.join("Default")).unwrap();
        symlink(&outside, root.join("Default")).unwrap();
        let result = apply_at_for(&root, &config, &selected("Default"), &["yt".to_string()]);
        assert!(result.is_err());
        assert_eq!(fs::read(&outside_db).unwrap(), before);
        let _ = fs::remove_dir_all(base);
    }
}

#[cfg(test)]
mod stage2_regression_tests {
    use super::*;
    use std::collections::HashSet;

    const SCHEMA: &str = "CREATE TABLE keywords (id INTEGER PRIMARY KEY, short_name VARCHAR NOT NULL, keyword VARCHAR NOT NULL, favicon_url VARCHAR NOT NULL, url VARCHAR NOT NULL, originating_url VARCHAR, safe_for_autoreplace INTEGER, created_by_policy INTEGER, is_active INTEGER, last_modified INTEGER, date_created INTEGER, sync_guid VARCHAR);";

    struct OverrideReset;
    impl Drop for OverrideReset {
        fn drop(&mut self) {
            crate::chrome::set_chrome_running_override(None);
        }
    }

    fn fixture(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!(
            "chromify-stage2-bangs-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let root = base.join("chrome");
        let config = base.join("config");
        fs::create_dir_all(root.join("Default")).unwrap();
        fs::create_dir_all(&config).unwrap();
        run_sql(&root.join("Default/Web Data"), SCHEMA).unwrap();
        (base, root, config)
    }

    fn selected() -> profile::ActiveProfile {
        profile::ActiveProfile {
            dir: "Default".to_string(),
            name: "Default".to_string(),
        }
    }

    fn snapshot_bang() -> SnapshotBang {
        SnapshotBang {
            id: "yt".to_string(),
            keyword: "!yt".to_string(),
            name: "YouTube".to_string(),
            url: "https://www.youtube.com/results?search_query={searchTerms}".to_string(),
            builtin: true,
        }
    }

    #[test]
    fn sync_guids_use_system_randomness_and_have_uuid_v4_bits() {
        assert_eq!(
            uuid_v4_from_bytes([0_u8; 16]),
            "00000000-0000-4000-8000-000000000000"
        );
        let mut values = HashSet::new();
        for _ in 0..64 {
            let guid = new_sync_guid().expect("system randomness");
            assert_eq!(guid.len(), 36);
            assert_eq!(guid.as_bytes()[14], b'4');
            assert!(matches!(guid.as_bytes()[19], b'8' | b'9' | b'a' | b'b'));
            values.insert(guid);
        }
        assert_eq!(values.len(), 64, "random UUIDs collided");

        let mut custom_ids = HashSet::new();
        for _ in 0..64 {
            let id = new_custom_id().expect("system randomness");
            assert!(id.starts_with("custom-"));
            let uuid = &id["custom-".len()..];
            assert_eq!(uuid.len(), 36);
            assert_eq!(uuid.as_bytes()[14], b'4');
            custom_ids.insert(id);
        }
        assert_eq!(custom_ids.len(), 64, "random custom IDs collided");
    }

    #[test]
    fn corrupt_configuration_and_invalid_selections_never_touch_web_data() {
        let (base, root, config) = fixture("checked-configuration");
        let _reset = OverrideReset;
        crate::chrome::set_chrome_running_override(Some(Ok(false)));
        let selected = selected();
        let db = root.join("Default/Web Data");
        let before = fs::read(&db).unwrap();

        let damaged = b"{not json".to_vec();
        fs::write(config.join(CUSTOM_FILE), &damaged).unwrap();
        assert!(load_custom(&config).is_err());
        assert!(all_bangs(&config).is_err());
        assert!(apply_at_for(&root, &config, &selected, &["yt".to_string()]).is_err());
        assert_eq!(fs::read(config.join(CUSTOM_FILE)).unwrap(), damaged);
        assert_eq!(fs::read(&db).unwrap(), before);

        fs::write(config.join(CUSTOM_FILE), b"[]").unwrap();
        let unknown = apply_at_for(&root, &config, &selected, &["not-a-bang".to_string()])
            .unwrap_err();
        assert!(unknown.contains("Unknown bang"));
        let duplicate = apply_at_for(
            &root,
            &config,
            &selected,
            &["yt".to_string(), "yt".to_string()],
        )
        .unwrap_err();
        assert!(duplicate.contains("more than once"));
        assert_eq!(fs::read(&db).unwrap(), before);

        fs::write(config.join(OVERRIDES_FILE), b"not json").unwrap();
        assert!(all_bangs(&config).is_err());
        assert!(apply_at_for(&root, &config, &selected, &["yt".to_string()]).is_err());
        assert_eq!(fs::read(&db).unwrap(), before);
        crate::chrome::set_chrome_running_override(None);
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn running_chrome_and_probe_errors_block_every_web_data_mutation() {
        let (base, root, config) = fixture("running-guard");
        let _reset = OverrideReset;
        crate::chrome::set_chrome_running_override(Some(Ok(false)));
        let selected = selected();
        apply_at_for(&root, &config, &selected, &["yt".to_string()]).unwrap();
        let db = root.join("Default/Web Data");
        let before = fs::read(&db).unwrap();
        let new = BangDef {
            id: "yt".to_string(),
            keyword: "!tube".to_string(),
            name: "Tube".to_string(),
            url: "https://www.youtube.com/results?search_query={searchTerms}".to_string(),
            builtin: true,
        };

        crate::chrome::set_chrome_running_override(Some(Ok(true)));
        let edit = sync_edited_row(&root, &config, &selected, "!yt", &new);
        let delete = remove_managed_row(&root, &config, &selected, "!yt");
        let reset = reset_at_for(&root, &config, &selected);
        let restore = restore_rows_at_for(&root, &config, &selected, &[snapshot_bang()]);
        crate::chrome::set_chrome_running_override(Some(Err("ps unavailable".to_string())));
        let apply = apply_at_for(&root, &config, &selected, &["gh".to_string()]);
        let reset_after_probe_error = reset_at_for(&root, &config, &selected);
        crate::chrome::set_chrome_running_override(None);

        let results: Vec<Result<(), String>> = vec![
            edit.map(|_| ()),
            delete.map(|_| ()),
            reset.map(|_| ()),
            restore.map(|_| ()),
            apply.map(|_| ()),
            reset_after_probe_error.map(|_| ()),
        ];
        for result in results {
            assert!(result.is_err(), "a mutation unexpectedly succeeded");
        }
        assert_eq!(fs::read(&db).unwrap(), before);
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn running_chrome_returns_a_friendly_message_before_touching_web_data_or_backups() {
        let (base, root, config) = fixture("running-message");
        let _reset = OverrideReset;
        crate::chrome::set_chrome_running_override(Some(Ok(true)));
        let selected = selected();

        let apply = apply_at_for(&root, &config, &selected, &["yt".to_string()]).unwrap_err();
        let reset = reset_at_for(&root, &config, &selected).unwrap_err();
        let status = status_at_for(&root, &config, &selected).unwrap_err();
        let missing = missing_at_for(&root, &config, &selected).unwrap_err();
        crate::chrome::set_chrome_running_override(None);

        let expected = crate::chrome::CHROME_RUNNING_UPDATE_MESSAGE;
        assert_eq!(apply, expected);
        assert_eq!(reset, expected);
        assert_eq!(status, expected);
        assert_eq!(missing, expected);
        assert!(!config.join("backups").exists(), "no backup may be created");
        assert!(
            !config.join("backups").exists(),
            "no snapshot or backup may be attempted while Chrome is running"
        );
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn missing_database_never_reports_an_edit_delete_or_restore_as_success() {
        let (base, root, config) = fixture("missing-db-guard");
        let _reset = OverrideReset;
        crate::chrome::set_chrome_running_override(Some(Ok(false)));
        let selected = selected();
        apply_at_for(&root, &config, &selected, &["yt".to_string()]).unwrap();
        let db = root.join("Default/Web Data");
        fs::remove_file(&db).unwrap();
        let new = BangDef {
            id: "yt".to_string(),
            keyword: "!tube".to_string(),
            name: "Tube".to_string(),
            url: "https://www.youtube.com/results?search_query={searchTerms}".to_string(),
            builtin: true,
        };

        let edit = sync_edited_row(&root, &config, &selected, "!yt", &new);
        let delete = remove_managed_row(&root, &config, &selected, "!yt");
        let reset = reset_at_for(&root, &config, &selected);
        let restore = restore_rows_at_for(&root, &config, &selected, &[snapshot_bang()]);
        crate::chrome::set_chrome_running_override(None);
        let results: Vec<Result<(), String>> = vec![
            edit.map(|_| ()),
            delete.map(|_| ()),
            reset.map(|_| ()),
            restore.map(|_| ()),
        ];
        for result in results {
            assert!(result.is_err(), "a missing database was reported as success");
        }
        let _ = fs::remove_dir_all(base);
    }
}
