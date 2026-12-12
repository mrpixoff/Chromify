use crate::profile;
use crate::state::{self, SnapshotBang};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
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
static GUID_COUNTER: AtomicU64 = AtomicU64::new(0);
const MANAGED_FILE: &str = "bangs-managed.json";
const CUSTOM_FILE: &str = "bangs-custom.json";
const WEB_DATA_BACKUP: &str = "Web Data.bak";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CustomBang {
    id: String,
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
}

/// Chrome stores timestamps as Windows FILETIME (100 ns ticks since 1601).
fn now_filetime() -> i64 {
    const WINDOWS_EPOCH_OFFSET_SECS: i64 = 11_644_473_600;
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| (d.as_secs() as i64 + WINDOWS_EPOCH_OFFSET_SECS).saturating_mul(10_000_000))
        .unwrap_or(0)
}

fn splitmix64(value: u64) -> u64 {
    let mut z = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A UUID v4-shaped value, unique per inserted keyword.
fn new_sync_guid() -> String {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let counter = GUID_COUNTER.fetch_add(1, Ordering::Relaxed) as u128;
    let mixed = (stamp ^ (counter << 64)) as u64;
    let a = splitmix64(mixed);
    let b = splitmix64(a);
    format!(
        "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
        (a >> 32) as u32,
        (a >> 16) & 0xffff,
        a & 0x0fff,
        0x8000 | ((b >> 48) & 0x3fff),
        b & 0xffff_ffff_ffff,
    )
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

fn isolated() -> bool {
    std::env::var_os("CHROMIFY_CHROME_ROOT").is_some()
}

fn chrome_running() -> bool {
    let Ok(output) = Command::new("ps").args(["-axo", "comm="]).output() else {
        return false;
    };
    String::from_utf8_lossy(&output.stdout).lines().any(|line| {
        let command = line.trim().trim_end_matches('\0');
        command == "Google Chrome"
            || command == "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
            || command.ends_with("/Google Chrome.app/Contents/MacOS/Google Chrome")
    })
}

fn web_data_path(root: &Path) -> PathBuf {
    profile::active_profile(root).path(root).join("Web Data")
}

/// Quotes a value for SQLite's single-quoted string syntax.
fn sql_text(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn run_sql(db: &Path, sql: &str) -> Result<String, String> {
    let mut child = Command::new("/usr/bin/sqlite3")
        .args(["-batch", "-json"])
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
    let sql = "SELECT id, keyword FROM keywords;";
    let raw = run_sql(db, sql)?;
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str::<Vec<KeywordRow>>(raw)
        .map_err(|error| format!("Could not read Chrome keywords: {error}"))
}

/// Reads the database through a throwaway copy so it never locks or observes
/// Chrome's live writes. The `-wal`/`-shm` sidecars are copied too.
fn read_keywords_copy(db: &Path) -> Result<Vec<KeywordRow>, String> {
    if !db.is_file() {
        return Ok(Vec::new());
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "chromify-webdata-{}-{stamp}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).map_err(|error| format!("Could not create a temp folder: {error}"))?;
    let copy = dir.join("Web Data");
    let result = fs::copy(db, &copy)
        .map_err(|error| format!("Could not copy Chrome's Web Data: {error}"))
        .and_then(|_| {
            for suffix in ["-wal", "-shm"] {
                let source = db.with_file_name(format!("Web Data{suffix}"));
                if source.is_file() {
                    let _ = fs::copy(source, copy.with_file_name(format!("Web Data{suffix}")));
                }
            }
            read_keywords(&copy)
        });
    let _ = fs::remove_dir_all(&dir);
    result
}

fn missing_at(root: &Path, config: &Path) -> Vec<SnapshotBang> {
    let snapshot = state::load(config);
    if snapshot.bangs.is_empty() {
        return Vec::new();
    }
    let existing = read_keywords_copy(&web_data_path(root)).unwrap_or_default();
    snapshot
        .bangs
        .into_iter()
        .filter(|bang| !existing.iter().any(|row| row.keyword == bang.keyword))
        .collect()
}

fn load_managed(config: &Path) -> Managed {
    let path = config.join(MANAGED_FILE);
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save_managed(config: &Path, managed: &Managed) -> Result<(), String> {
    let path = config.join(MANAGED_FILE);
    let raw = serde_json::to_string_pretty(managed)
        .map_err(|error| format!("Could not encode the managed list: {error}"))?;
    fs::write(path, raw).map_err(|error| format!("Could not save the managed list: {error}"))
}

fn load_custom(config: &Path) -> Vec<CustomBang> {
    let path = config.join(CUSTOM_FILE);
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save_custom(config: &Path, custom: &[CustomBang]) -> Result<(), String> {
    let path = config.join(CUSTOM_FILE);
    let raw = serde_json::to_string_pretty(custom)
        .map_err(|error| format!("Could not encode custom search engines: {error}"))?;
    fs::write(path, raw).map_err(|error| format!("Could not save custom search engines: {error}"))
}

fn backup_available(config: &Path) -> bool {
    config.join(WEB_DATA_BACKUP).is_file()
}

fn ensure_backup(root: &Path, config: &Path) -> Result<(), String> {
    let path = config.join(WEB_DATA_BACKUP);
    if path.is_file() {
        return Ok(());
    }
    let source = web_data_path(root);
    if !source.is_file() {
        return Err("Chrome's Web Data database was not found.".to_string());
    }
    fs::copy(&source, &path)
        .map(|_| ())
        .map_err(|error| format!("Could not back up Chrome's Web Data: {error}"))
}

fn status_at(root: &Path, config: &Path) -> BangsStatus {
    let active = profile::active_profile(root);
    let db = web_data_path(root);
    let existing = read_keywords_copy(&db).unwrap_or_default();
    let existing_keywords: Vec<&str> = existing.iter().map(|row| row.keyword.as_str()).collect();
    let managed = load_managed(config);
    let missing = missing_at(root, config);

    let mut bangs: Vec<BangState> = BUILTINS
        .iter()
        .map(|item| BangState {
            id: item.id.to_string(),
            keyword: item.keyword.to_string(),
            name: item.name.to_string(),
            url: item.url.to_string(),
            builtin: true,
            selected: existing_keywords.iter().any(|keyword| *keyword == item.keyword),
        })
        .collect();

    for custom in load_custom(config) {
        bangs.push(BangState {
            id: custom.id,
            keyword: custom.keyword.clone(),
            name: custom.name,
            url: custom.url,
            builtin: false,
            selected: existing_keywords.iter().any(|keyword| *keyword == custom.keyword),
        });
    }

    BangsStatus {
        bangs,
        chrome_running: !isolated() && chrome_running(),
        backup_available: backup_available(config),
        managed_count: managed.rows.len(),
        profile_name: active.name,
        missing_keywords: missing.iter().map(|bang| bang.keyword.clone()).collect(),
        missing_count: missing.len(),
    }
}

fn resolve<'a>(id: &str, custom: &'a [CustomBang]) -> Option<(String, String, String)> {
    if let Some(item) = BUILTINS.iter().find(|item| item.id == id) {
        return Some((item.keyword.to_string(), item.name.to_string(), item.url.to_string()));
    }
    custom
        .iter()
        .find(|item| item.id == id)
        .map(|item| (item.keyword.clone(), item.name.clone(), item.url.clone()))
}

fn apply_at(root: &Path, config: &Path, ids: &[String]) -> Result<BangsStatus, String> {

    let db = web_data_path(root);
    if !db.is_file() {
        return Err("Chrome's Web Data database was not found.".to_string());
    }

    ensure_backup(root, config)?;
    let custom = load_custom(config);
    let existing = read_keywords(&db)?;
    let mut managed = load_managed(config);
    let stamp = now_filetime();

    let desired: Vec<(String, String, String, String)> = ids
        .iter()
        .filter_map(|id| {
            resolve(id, &custom).map(|(keyword, name, url)| {
                (id.clone(), keyword, name, url)
            })
        })
        .collect();

    // Keywords that did not exist before are the only rows we may adopt into
    // the managed manifest; pre-existing user rows stay untouched.
    let newly_inserted: Vec<String> = desired
        .iter()
        .map(|(_, keyword, _, _)| keyword.clone())
        .filter(|keyword| !existing.iter().any(|row| &row.keyword == keyword))
        .collect();

    let mut statements = String::from("BEGIN;\n");

    for (_, keyword, name, url) in &desired {
        if let Some(row) = existing.iter().find(|row| &row.keyword == keyword) {
            // Only refresh rows Chromify already owns. A keyword the user made
            // by hand is left exactly as it is.
            if managed.rows.iter().any(|entry| entry.id == row.id) {
                statements.push_str(&format!(
                    "UPDATE keywords SET short_name={}, url={}, originating_url={}, safe_for_autoreplace=0, is_active=1, last_modified={} WHERE id={};\n",
                    sql_text(name),
                    sql_text(url),
                    sql_text(ORIGIN_URL),
                    stamp,
                    row.id
                ));
            }
            continue;
        }

        statements.push_str(&format!(
            "INSERT INTO keywords (short_name, keyword, favicon_url, url, originating_url, safe_for_autoreplace, created_by_policy, is_active, last_modified, date_created, sync_guid) VALUES ({}, {}, '', {}, {}, 0, 0, 1, {}, {}, {});\n",
            sql_text(name),
            sql_text(keyword),
            sql_text(url),
            sql_text(ORIGIN_URL),
            stamp,
            stamp,
            sql_text(&new_sync_guid())
        ));
    }

    // Drop Chromify rows that are no longer selected.
    managed.rows.retain(|entry| {
        let keep = desired.iter().any(|(_, keyword, _, _)| *keyword == entry.keyword);
        if !keep {
            statements.push_str(&format!(
                "DELETE FROM keywords WHERE id={} AND originating_url={};\n",
                entry.id,
                sql_text(ORIGIN_URL)
            ));
        }
        keep
    });

    statements.push_str("COMMIT;\n");
    run_sql(&db, &statements)?;

    // Re-read ids so the manifest tracks exactly the rows we inserted.
    let after = read_keywords(&db)?;
    for keyword in &newly_inserted {
        if let Some(row) = after.iter().find(|row| &row.keyword == keyword) {
            if !managed.rows.iter().any(|entry| entry.id == row.id) {
                managed.rows.push(ManagedRow {
                    id: row.id,
                    keyword: keyword.clone(),
                });
            }
        }
    }
    // Forget rows that vanished.
    managed.rows.retain(|entry| after.iter().any(|row| row.id == entry.id));
    save_managed(config, &managed)?;

    let snapshot = desired
        .iter()
        .map(|(id, keyword, name, url)| SnapshotBang {
            id: id.clone(),
            keyword: keyword.clone(),
            name: name.clone(),
            url: url.clone(),
            builtin: BUILTINS.iter().any(|item| item.id == id),
        })
        .collect();
    let _ = state::update_bangs(config, snapshot);

    Ok(status_at(root, config))
}

fn reset_at(root: &Path, config: &Path) -> Result<BangsStatus, String> {
    let db = web_data_path(root);
    if db.is_file() {
        let managed = load_managed(config);
        let mut statements = String::from("BEGIN;\n");
        for entry in &managed.rows {
            statements.push_str(&format!(
                "DELETE FROM keywords WHERE id={} AND originating_url={};\n",
                entry.id,
                sql_text(ORIGIN_URL)
            ));
        }
        // Catch any Chromify row even if the manifest was lost.
        statements.push_str(&format!(
            "DELETE FROM keywords WHERE originating_url={};\n",
            sql_text(ORIGIN_URL)
        ));
        statements.push_str("COMMIT;\n");
        run_sql(&db, &statements)?;
    }
    save_managed(config, &Managed::default())?;
    let _ = state::update_bangs(config, Vec::new());
    let _ = state::clear_sync_state(config);
    Ok(status_at(root, config))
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

#[tauri::command]
pub fn bangs_status() -> Result<BangsStatus, String> {
    Ok(status_at(&chrome_root()?, &config_dir()?))
}

#[tauri::command]
pub fn bangs_add_custom(short_name: String, name: String, url: String) -> Result<BangsStatus, String> {
    let keyword = normalize_keyword(&short_name)?;
    let name = name.trim().to_string();
    let url = url.trim().to_string();
    if name.is_empty() {
        return Err("Enter a name for the search engine.".to_string());
    }
    if !url.contains("{searchTerms}") {
        return Err("The URL must contain {searchTerms}.".to_string());
    }
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("The URL must start with https:// or http://.".to_string());
    }

    let config = config_dir()?;
    let mut custom = load_custom(&config);
    if let Some(existing) = custom.iter().find(|item| item.keyword == keyword) {
        return Err(format!("“{}” is already in the list.", existing.keyword));
    }
    let id = format!(
        "custom-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    );
    custom.push(CustomBang {
        id,
        keyword,
        name,
        url,
    });
    save_custom(&config, &custom)?;
    Ok(status_at(&chrome_root()?, &config))
}

#[tauri::command]
pub fn bangs_apply(ids: Vec<String>) -> Result<BangsStatus, String> {
    if !isolated() && chrome_running() {
        return Err("Chrome is running. Quit it or use Restart, then try again.".to_string());
    }
    apply_at(&chrome_root()?, &config_dir()?, &ids)
}

#[tauri::command]
pub fn bangs_reset() -> Result<BangsStatus, String> {
    reset_at(&chrome_root()?, &config_dir()?)
}

/// Inserts the snapshot bangs that are missing from Chrome's database. Runs
/// only after Chrome is closed, so it writes to the real Web Data directly.
fn restore_rows_at(root: &Path, config: &Path, missing: &[SnapshotBang]) -> Result<usize, String> {
    if missing.is_empty() {
        return Ok(0);
    }
    let db = web_data_path(root);
    if !db.is_file() {
        return Err("Chrome's Web Data database was not found.".to_string());
    }
    ensure_backup(root, config)?;
    let existing = read_keywords(&db)?;
    let mut managed = load_managed(config);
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
            sql_text(&new_sync_guid())
        ));
        inserted.push(bang.keyword.clone());
    }
    statements.push_str("COMMIT;\n");
    run_sql(&db, &statements)?;

    let after = read_keywords(&db)?;
    managed.rows.retain(|entry| after.iter().any(|row| row.id == entry.id));
    for keyword in &inserted {
        if let Some(row) = after.iter().find(|row| &row.keyword == keyword) {
            managed.rows.retain(|entry| entry.keyword != *keyword);
            managed.rows.push(ManagedRow {
                id: row.id,
                keyword: keyword.clone(),
            });
        }
    }
    save_managed(config, &managed)?;
    Ok(inserted.len())
}

/// Quits Chrome if needed, waits without ever sending SIGKILL, then restores
/// the missing bangs and reopens Chrome when it was running before.
fn restore_missing_with_timeout<FR, FQ, FO>(
    root: &Path,
    config: &Path,
    timeout: Duration,
    is_running: FR,
    quit: FQ,
    open: FO,
) -> Result<RestoreOutcome, String>
where
    FR: Fn() -> bool,
    FQ: Fn(),
    FO: Fn() -> Result<(), String>,
{
    let was_running = is_running();
    if was_running {
        quit();
        crate::chrome::wait_until_closed(timeout, &is_running)?;
    }

    let missing = missing_at(root, config);
    let restored = restore_rows_at(root, config, &missing)?;
    let _ = state::clear_sync_state(config);

    if was_running {
        open()?;
    }
    Ok(RestoreOutcome {
        restored,
        relaunched: was_running,
    })
}

pub fn restore_missing() -> Result<RestoreOutcome, String> {
    restore_missing_with_timeout(
        &chrome_root()?,
        &config_dir()?,
        Duration::from_secs(10),
        crate::chrome::is_running,
        crate::chrome::quit,
        crate::chrome::open,
    )
}

#[tauri::command]
pub fn bangs_restore_missing() -> Result<BangsStatus, String> {
    restore_missing()?;
    Ok(status_at(&chrome_root()?, &config_dir()?))
}

/// Missing snapshot bangs, read through a temporary copy of `Web Data`.
pub fn missing_bangs() -> Result<Vec<SnapshotBang>, String> {
    Ok(missing_at(&chrome_root()?, &config_dir()?))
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

        let status = status_at(&root, &config);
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
    fn status_marks_pre_existing_user_keywords_as_selected() {
        let (root, config) = temp_dirs("preexisting");
        run_sql(
            &web_data_path(&root),
            "INSERT INTO keywords (short_name, keyword, favicon_url, url, safe_for_autoreplace, is_active) VALUES ('Mine YT', '!yt', '', 'https://example.com/?q={searchTerms}', 0, 1);",
        )
        .unwrap();
        let status = status_at(&root, &config);
        let yt = status.bangs.iter().find(|bang| bang.id == "yt").unwrap();
        assert!(yt.selected);
    }

    #[test]
    fn missing_bangs_are_detected_and_restored_on_a_copy() {
        let (root, config) = temp_dirs("restore");
        apply_at(&root, &config, &["yt".to_string(), "gh".to_string()]).unwrap();

        run_sql(&web_data_path(&root), "DELETE FROM keywords WHERE keyword='!yt';").unwrap();
        let missing = missing_at(&root, &config);
        assert_eq!(missing.len(), 1);
        assert_eq!(missing[0].keyword, "!yt");

        let outcome = restore_missing_with_timeout(
            &root,
            &config,
            Duration::from_millis(200),
            || false,
            || {},
            || Ok(()),
        )
        .expect("restore");
        assert_eq!(outcome.restored, 1);
        assert!(!outcome.relaunched);

        let after = keywords(&root);
        assert!(after.contains(&"!yt".to_string()));
        assert!(after.contains(&"!gh".to_string()));
        assert!(missing_at(&root, &config).is_empty());
    }

    #[test]
    fn restore_is_cancelled_when_chrome_does_not_quit() {
        let (root, config) = temp_dirs("restore-timeout");
        apply_at(&root, &config, &["yt".to_string()]).unwrap();
        run_sql(&web_data_path(&root), "DELETE FROM keywords WHERE keyword='!yt';").unwrap();

        let before = keywords(&root);
        let result = restore_missing_with_timeout(
            &root,
            &config,
            Duration::from_millis(150),
            || true,
            || {},
            || Ok(()),
        );
        assert!(result.is_err(), "restore must stop after the timeout");
        assert_eq!(keywords(&root), before, "the database must be untouched");
        assert!(!before.contains(&"!yt".to_string()));
    }

    #[test]
    fn status_reports_missing_count_from_the_snapshot() {
        let (root, config) = temp_dirs("missing-status");
        apply_at(&root, &config, &["yt".to_string(), "gh".to_string()]).unwrap();
        run_sql(&web_data_path(&root), "DELETE FROM keywords WHERE keyword='!gh';").unwrap();

        let status = status_at(&root, &config);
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
        let status = bangs_apply(vec!["yt".to_string()]).expect("apply");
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
        let applied = bangs_apply(vec!["yt".to_string(), "gh".to_string()]).expect("apply");
        let after = keywords(&root);
        eprintln!("after apply: {:?} (managed {})", after, applied.managed_count);
        assert!(after.contains(&"!yt".to_string()));
        assert!(after.contains(&"!gh".to_string()));

        let reset = bangs_reset().expect("reset");
        let cleared = keywords(&root);
        eprintln!("after reset: {:?} (managed {})", cleared, reset.managed_count);
        assert!(!cleared.contains(&"!yt".to_string()));
        assert!(cleared.iter().any(|keyword| keyword == "google.com"));
    }
}
