use crate::state::ResourceMode;
use plist::{Dictionary, Value};
use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const DOMAIN: &str = "com.google.Chrome";

/// Every Chrome policy that belongs to the resource-mode switch. `off` removes
/// all of them; each mode writes its own subset and clears the rest.
const RESOURCE_KEYS: [&str; 6] = [
    "HighEfficiencyModeEnabled",
    "HighEfficiencyModeTimeBeforeDiscardInMinutes",
    "BatterySaverModeAvailability",
    "NetworkPredictionOptions",
    "IntensiveWakeUpThrottlingEnabled",
    "HardwareAccelerationModeEnabled",
];

fn resource_targets(mode: ResourceMode) -> Vec<(&'static str, Option<PolicyValue>)> {
    let bool_value = |flag: bool| Some(PolicyValue::Bool(flag));
    let int_value = |number: i64| Some(PolicyValue::Int(number));

    match mode {
        ResourceMode::Off => RESOURCE_KEYS.iter().map(|key| (*key, None)).collect(),
        ResourceMode::Auto => vec![
            ("HighEfficiencyModeEnabled", bool_value(true)),
            ("HighEfficiencyModeTimeBeforeDiscardInMinutes", None),
            ("BatterySaverModeAvailability", int_value(1)),
            ("NetworkPredictionOptions", int_value(0)),
            ("IntensiveWakeUpThrottlingEnabled", None),
            ("HardwareAccelerationModeEnabled", None),
        ],
        ResourceMode::Eco => vec![
            ("HighEfficiencyModeEnabled", bool_value(true)),
            (
                "HighEfficiencyModeTimeBeforeDiscardInMinutes",
                int_value(10),
            ),
            ("BatterySaverModeAvailability", int_value(2)),
            ("NetworkPredictionOptions", int_value(2)),
            ("IntensiveWakeUpThrottlingEnabled", None),
            ("HardwareAccelerationModeEnabled", None),
        ],
        ResourceMode::Max => vec![
            ("HighEfficiencyModeEnabled", bool_value(false)),
            ("HighEfficiencyModeTimeBeforeDiscardInMinutes", None),
            ("BatterySaverModeAvailability", int_value(0)),
            ("NetworkPredictionOptions", int_value(0)),
            ("IntensiveWakeUpThrottlingEnabled", bool_value(false)),
            ("HardwareAccelerationModeEnabled", bool_value(true)),
        ],
    }
}

#[cfg(test)]
fn apply_resource_targets(dict: &mut Dictionary, mode: ResourceMode) {
    for (key, value) in resource_targets(mode) {
        match value {
            Some(value) => {
                dict.insert(key.to_string(), value.to_plist());
            }
            None => {
                dict.remove(key);
            }
        }
    }
}

fn apply_resource_policies(mode: ResourceMode) -> Result<(), String> {
    ensure_backup()?;
    for (key, value) in resource_targets(mode) {
        match value {
            Some(value) => write_value(key, &value.to_plist())?,
            None => delete_key(key)?,
        }
    }
    Ok(())
}

/// Removes every resource-mode policy and stores `off`. Used by Reset All.
pub fn reset_resource_mode() -> Result<(), String> {
    ensure_backup()?;
    for key in RESOURCE_KEYS {
        delete_key(key)?;
    }
    let config = config_dir()?;
    crate::state::save_resource_mode(&config, ResourceMode::Off)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceModeStatus {
    pub mode: ResourceMode,
}

#[tauri::command]
pub fn resource_mode_status() -> Result<ResourceModeStatus, String> {
    let config = config_dir()?;
    let mode = crate::state::load_resource_mode_checked(&config)?;
    Ok(ResourceModeStatus { mode })
}

#[tauri::command]
pub fn set_resource_mode(mode: ResourceMode) -> Result<ResourceModeStatus, String> {
    apply_resource_policies(mode)?;
    let config = config_dir()?;
    crate::state::save_resource_mode(&config, mode)?;
    crate::chrome::set_renderer_policy(mode)?;
    Ok(ResourceModeStatus { mode })
}

#[derive(Clone, Copy)]
enum PolicyValue {
    Bool(bool),
    Int(i64),
    Str(&'static str),
    StrList(&'static [&'static str]),
}

impl PolicyValue {
    fn matches(self, value: &Value) -> bool {
        match self {
            PolicyValue::Bool(expected) => value.as_boolean() == Some(expected),
            PolicyValue::Int(expected) => value.as_signed_integer() == Some(expected),
            PolicyValue::Str(expected) => {
                value.as_string().map(|actual| actual == expected).unwrap_or(false)
            }
            PolicyValue::StrList(expected) => {
                let Some(array) = value.as_array() else {
                    return false;
                };
                array.len() == expected.len()
                    && array
                        .iter()
                        .zip(expected.iter())
                        .all(|(actual, wanted)| actual.as_string() == Some(*wanted))
            }
        }
    }

    fn to_plist(self) -> Value {
        match self {
            PolicyValue::Bool(value) => Value::Boolean(value),
            PolicyValue::Int(value) => Value::Integer(value.into()),
            PolicyValue::Str(value) => Value::String(value.to_string()),
            PolicyValue::StrList(values) => {
                Value::Array(values.iter().map(|value| Value::String(value.to_string())).collect())
            }
        }
    }
}

struct Tweak {
    id: &'static str,
    category: &'static str,
    keys: &'static [(&'static str, PolicyValue)],
}

/// Every tweak maps to real, documented Chrome policies. All of them represent
/// the "off / privacy-first" state, so a fresh install starts unmodified.
const TWEAKS: &[Tweak] = &[
    Tweak {
        id: "lens",
        category: "interface",
        keys: &[
            ("GoogleLensDesktopEnabled", PolicyValue::Bool(false)),
            ("LensOverlaySettings", PolicyValue::Int(1)),
        ],
    },
    Tweak {
        id: "promotions",
        category: "interface",
        keys: &[("PromotionsEnabled", PolicyValue::Bool(false))],
    },
    Tweak {
        id: "backgroundMode",
        category: "privacy",
        keys: &[("BackgroundModeEnabled", PolicyValue::Bool(false))],
    },
    Tweak {
        id: "metrics",
        category: "privacy",
        keys: &[("MetricsReportingEnabled", PolicyValue::Bool(false))],
    },
    Tweak {
        id: "httpsOnly",
        category: "privacy",
        keys: &[("HttpsOnlyMode", PolicyValue::Str("force_enabled"))],
    },
    Tweak {
        id: "webrtcLeak",
        category: "privacy",
        keys: &[(
            "WebRtcIPHandling",
            PolicyValue::Str("disable_non_proxied_udp"),
        )],
    },
    Tweak {
        id: "blockNotifications",
        category: "privacy",
        keys: &[("DefaultNotificationsSetting", PolicyValue::Int(2))],
    },
    Tweak {
        id: "blockGeolocation",
        category: "privacy",
        keys: &[("DefaultGeolocationSetting", PolicyValue::Int(2))],
    },
    // Sync can overwrite locally changed preferences. This disables only the
    // Preferences data type; SyncDisabled itself is never touched.
    Tweak {
        id: "syncPreferences",
        category: "privacy",
        keys: &[(
            "SyncTypesListDisabled",
            PolicyValue::StrList(&["preferences"]),
        )],
    },
    // AI is opt-in, one feature at a time. We deliberately never set
    // GenAiDefaultSettings: turning off a single item must not mute them all.
    Tweak {
        id: "aiMode",
        category: "ai",
        keys: &[("AIModeSettings", PolicyValue::Int(1))],
    },
    Tweak {
        id: "gemini",
        category: "ai",
        keys: &[("GeminiSettings", PolicyValue::Int(1))],
    },
    Tweak {
        id: "localModel",
        category: "ai",
        keys: &[("GenAILocalFoundationalModelSettings", PolicyValue::Int(1))],
    },
    Tweak {
        id: "helpMeWrite",
        category: "ai",
        keys: &[("HelpMeWriteSettings", PolicyValue::Int(2))],
    },
    Tweak {
        id: "historySearch",
        category: "ai",
        keys: &[("HistorySearchSettings", PolicyValue::Int(2))],
    },
    Tweak {
        id: "tabCompare",
        category: "ai",
        keys: &[("TabCompareSettings", PolicyValue::Int(2))],
    },
    Tweak {
        id: "createThemes",
        category: "ai",
        keys: &[("CreateThemesSettings", PolicyValue::Int(2))],
    },
    Tweak {
        id: "devtoolsAi",
        category: "ai",
        keys: &[("DevToolsGenAiSettings", PolicyValue::Int(2))],
    },
];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TweakState {
    pub id: String,
    pub category: String,
    pub enabled: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PolicyStatus {
    pub tweaks: Vec<TweakState>,
    pub backup_available: bool,
}

#[cfg(test)]
fn defaults_command() -> Command {
    let program = std::env::var_os("CHROMIFY_DEFAULTS_COMMAND")
        .unwrap_or_else(|| "/usr/bin/defaults".into());
    Command::new(program)
}

#[cfg(not(test))]
fn defaults_command() -> Command {
    Command::new("/usr/bin/defaults")
}

fn config_dir() -> Result<PathBuf, String> {
    crate::state::config_dir()
}

fn backup_path() -> Result<PathBuf, String> {
    Ok(config_dir()?.join("backup.plist"))
}

fn backup_available() -> Result<bool, String> {
    let path = backup_path()?;
    match fs::metadata(&path) {
        Ok(metadata) if metadata.is_file() => Ok(true),
        Ok(_) => Err(format!("Policy backup is not a regular file: {}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("Could not inspect policy backup {}: {error}", path.display())),
    }
}

fn find_tweak(id: &str) -> Option<&'static Tweak> {
    TWEAKS.iter().find(|tweak| tweak.id == id)
}

fn known_keys() -> impl Iterator<Item = &'static str> {
    TWEAKS.iter().flat_map(|tweak| tweak.keys.iter().map(|(key, _)| *key))
}

fn tweak_enabled(dict: &Dictionary, tweak: &Tweak) -> bool {
    tweak
        .keys
        .iter()
        .all(|(key, expected)| dict.get(key).is_some_and(|value| expected.matches(value)))
}

fn enabled_ids() -> Result<Vec<String>, String> {
    let dict = read_domain()?;
    Ok(TWEAKS
        .iter()
        .filter(|tweak| tweak_enabled(&dict, tweak))
        .map(|tweak| tweak.id.to_string())
        .collect())
}

fn persist_snapshot() -> Result<(), String> {
    let config = config_dir()?;
    let policies = enabled_ids()?;
    crate::state::update_policies(&config, policies)
}

#[cfg(test)]
fn apply_tweak(dict: &mut Dictionary, tweak: &Tweak) {
    for (key, value) in tweak.keys {
        dict.insert((*key).to_string(), value.to_plist());
    }
}

#[cfg(test)]
fn revert_tweak(dict: &mut Dictionary, tweak: &Tweak) {
    for (key, _) in tweak.keys {
        dict.remove(*key);
    }
}

/// Returns the value that each known key should take to roll back to `backup`.
fn restore_targets(backup: &Dictionary) -> Vec<(&'static str, Option<Value>)> {
    known_keys()
        .map(|key| (key, backup.get(key).cloned()))
        .collect()
}

fn export_domain_bytes_using(mut command: Command) -> Result<Vec<u8>, String> {
    let output = command
        .args(["export", DOMAIN, "-"])
        .output()
        .map_err(|error| format!("Could not export the Chrome policies: {error}"))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "macOS refused to export the Chrome policies (status {}): {}",
            output.status,
            detail.trim()
        ));
    }
    if output.stdout.iter().all(|byte| byte.is_ascii_whitespace()) {
        return Err("macOS returned an empty Chrome policy plist.".to_string());
    }
    Ok(output.stdout)
}

fn export_domain_bytes() -> Result<Vec<u8>, String> {
    export_domain_bytes_using(defaults_command())
}

fn parse_domain_plist(bytes: &[u8]) -> Result<Dictionary, String> {
    if bytes.iter().all(|byte| byte.is_ascii_whitespace()) {
        return Err("The Chrome policy plist is empty.".to_string());
    }
    let value = Value::from_reader(std::io::Cursor::new(bytes))
        .map_err(|error| format!("The Chrome policy plist is invalid: {error}"))?;
    value
        .as_dictionary()
        .cloned()
        .ok_or_else(|| "The Chrome policy plist is not a dictionary.".to_string())
}

fn read_domain() -> Result<Dictionary, String> {
    let bytes = export_domain_bytes()?;
    parse_domain_plist(&bytes)
}

fn write_value(key: &str, value: &Value) -> Result<(), String> {
    let mut command = defaults_command();
    command.args(["write", DOMAIN, key]);
    match value {
        Value::Boolean(flag) => {
            command.args(["-bool", if *flag { "YES" } else { "NO" }]);
        }
        Value::Integer(number) => {
            command.args(["-int", &number.to_string()]);
        }
        Value::Real(number) => {
            command.args(["-float", &number.to_string()]);
        }
        Value::String(text) => {
            command.arg("-string").arg(text);
        }
        Value::Array(items) => {
            command.arg("-array");
            for item in items {
                match item.as_string() {
                    Some(text) => {
                        command.arg(text);
                    }
                    None => return Err("Unsupported list item type.".to_string()),
                }
            }
        }
        _ => return Err("Unsupported preference value type.".to_string()),
    }
    let status = command
        .status()
        .map_err(|error| format!("Could not write the Chrome preference: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "macOS refused to write Chrome preference {key} (status {status})."
        ))
    }
}

fn delete_key(key: &str) -> Result<(), String> {
    let status = defaults_command()
        .args(["delete", DOMAIN, key])
        .status()
        .map_err(|error| format!("Could not delete Chrome preference {key}: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "macOS refused to delete Chrome preference {key} (status {status})."
        ))
    }
}

fn ensure_backup() -> Result<(), String> {
    let path = backup_path()?;
    if backup_available()? {
        // Never replace a damaged restore point with a fresh export.
        read_backup()?;
        return Ok(());
    }

    let bytes = export_domain_bytes()?;
    // Validate before creating the file. In particular, a failed export must
    // never turn into a plausible but empty backup which reset later trusts.
    parse_domain_plist(&bytes)
        .map_err(|error| format!("Refusing to save the policy backup: {error}"))?;
    crate::state::write_atomic(&path, &bytes)
        .map_err(|error| format!("Could not save the policy backup: {error}"))
}

fn read_backup() -> Result<Dictionary, String> {
    let path = backup_path()?;
    let bytes = fs::read(&path)
        .map_err(|error| format!("Could not read the policy backup {}: {error}", path.display()))?;
    parse_domain_plist(&bytes)
        .map_err(|error| format!("Invalid policy backup {}: {error}", path.display()))
}

#[tauri::command]
pub fn policies_status() -> Result<PolicyStatus, String> {
    let dict = read_domain()?;
    Ok(PolicyStatus {
        tweaks: TWEAKS
            .iter()
            .map(|tweak| TweakState {
                id: tweak.id.to_string(),
                category: tweak.category.to_string(),
                enabled: tweak_enabled(&dict, tweak),
            })
            .collect(),
        backup_available: backup_available()?,
    })
}

#[tauri::command]
pub fn set_policy(id: String, enabled: bool) -> Result<PolicyStatus, String> {
    let tweak = find_tweak(&id).ok_or_else(|| format!("Unknown tweak: {id}"))?;
    ensure_backup()?;

    if enabled {
        for (key, value) in tweak.keys {
            write_value(key, &value.to_plist())?;
        }
    } else {
        for (key, _) in tweak.keys {
            delete_key(key)?;
        }
    }

    persist_snapshot()?;
    policies_status()
}

#[tauri::command]
pub fn reset_policies() -> Result<PolicyStatus, String> {
    ensure_backup()?;
    let backup = read_backup()?;

    for (key, value) in restore_targets(&backup) {
        // Ignore the marker used for an originally-empty domain.
        if key == "chromify.empty" {
            continue;
        }
        match value {
            Some(value) => write_value(key, &value)?,
            None => delete_key(key)?,
        }
    }

    persist_snapshot()?;
    policies_status()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dict_with(pairs: &[(&str, Value)]) -> Dictionary {
        let mut dict = Dictionary::new();
        for (key, value) in pairs {
            dict.insert((*key).to_string(), value.clone());
        }
        dict
    }

    #[test]
    fn tweak_detection_requires_all_keys_to_match() {
        let tweak = find_tweak("lens").expect("lens tweak");
        let full = dict_with(&[
            ("GoogleLensDesktopEnabled", Value::Boolean(false)),
            ("LensOverlaySettings", Value::Integer(1.into())),
        ]);
        assert!(tweak_enabled(&full, tweak));

        let partial = dict_with(&[("GoogleLensDesktopEnabled", Value::Boolean(false))]);
        assert!(!tweak_enabled(&partial, tweak));

        let wrong = dict_with(&[
            ("GoogleLensDesktopEnabled", Value::Boolean(true)),
            ("LensOverlaySettings", Value::Integer(1.into())),
        ]);
        assert!(!tweak_enabled(&wrong, tweak));
    }

    #[test]
    fn applying_and_reverting_restores_the_dictionary() {
        let original = dict_with(&[
            ("SomeOtherKey", Value::String("keep".into())),
            ("BackgroundModeEnabled", Value::Boolean(true)),
        ]);
        let mut working = original.clone();

        apply_tweak(&mut working, find_tweak("backgroundMode").unwrap());
        assert_eq!(working.get("BackgroundModeEnabled").unwrap().as_boolean(), Some(false));

        revert_tweak(&mut working, find_tweak("backgroundMode").unwrap());
        assert!(!working.contains_key("BackgroundModeEnabled"));
        assert_eq!(working.get("SomeOtherKey").unwrap().as_string(), Some("keep"));
    }

    #[test]
    fn sync_preferences_is_a_list_and_never_touches_sync_disabled() {
        let tweak = find_tweak("syncPreferences").expect("sync tweak");
        let mut dict = Dictionary::new();
        apply_tweak(&mut dict, tweak);

        assert!(tweak_enabled(&dict, tweak));
        let list = dict
            .get("SyncTypesListDisabled")
            .and_then(Value::as_array)
            .expect("array value");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].as_string(), Some("preferences"));
        assert!(!dict.contains_key("SyncDisabled"));

        // A different list must not count as enabled.
        dict.insert(
            "SyncTypesListDisabled".to_string(),
            Value::Array(vec![Value::String("bookmarks".into())]),
        );
        assert!(!tweak_enabled(&dict, tweak));
    }

    #[test]
    fn reset_restores_backed_up_values_and_drops_new_keys() {
        let backup = dict_with(&[("MetricsReportingEnabled", Value::Boolean(true))]);
        let mut current = backup.clone();
        apply_tweak(&mut current, find_tweak("metrics").unwrap());
        apply_tweak(&mut current, find_tweak("promotions").unwrap());
        assert_eq!(current.get("MetricsReportingEnabled").unwrap().as_boolean(), Some(false));
        assert!(current.contains_key("PromotionsEnabled"));

        for (key, value) in restore_targets(&backup) {
            match value {
                Some(value) => {
                    current.insert(key.to_string(), value);
                }
                None => {
                    current.remove(key);
                }
            }
        }

        assert_eq!(current.get("MetricsReportingEnabled").unwrap().as_boolean(), Some(true));
        assert!(!current.contains_key("PromotionsEnabled"));
    }

    #[test]
    fn policy_export_and_plist_reads_fail_closed() {
        let refused = export_domain_bytes_using(Command::new("/usr/bin/false")).unwrap_err();
        assert!(refused.contains("refused to export"), "{refused}");
        let empty = export_domain_bytes_using(Command::new("/usr/bin/true")).unwrap_err();
        assert!(empty.contains("empty"), "{empty}");

        let invalid = export_domain_bytes_using(Command::new("/bin/echo")).unwrap();
        assert!(parse_domain_plist(&invalid).is_err());
        assert!(parse_domain_plist(b"").is_err());

        let mut valid = Vec::new();
        Value::Dictionary(dict_with(&[("MetricsReportingEnabled", Value::Boolean(false))]))
            .to_writer_xml(&mut valid)
            .unwrap();
        assert!(parse_domain_plist(&valid).is_ok());
    }

    #[test]
    fn backup_plist_round_trips_through_a_file() {
        let dir = std::env::temp_dir().join(format!("chromify-policy-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("backup.plist");

        let dict = dict_with(&[
            ("MetricsReportingEnabled", Value::Boolean(false)),
            ("HttpsOnlyMode", Value::String("force_enabled".into())),
        ]);
        Value::Dictionary(dict.clone()).to_file_xml(&path).unwrap();
        let loaded = Value::from_file(&path).unwrap();
        assert_eq!(loaded.as_dictionary(), Some(&dict));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn privacy_policies_write_the_exact_chrome_values() {
        let mut dict = Dictionary::new();
        apply_tweak(&mut dict, find_tweak("webrtcLeak").unwrap());
        apply_tweak(&mut dict, find_tweak("blockNotifications").unwrap());
        apply_tweak(&mut dict, find_tweak("blockGeolocation").unwrap());

        assert_eq!(
            dict.get("WebRtcIPHandling").and_then(Value::as_string),
            Some("disable_non_proxied_udp")
        );
        assert_eq!(
            dict.get("DefaultNotificationsSetting")
                .and_then(Value::as_signed_integer),
            Some(2)
        );
        assert_eq!(
            dict.get("DefaultGeolocationSetting")
                .and_then(Value::as_signed_integer),
            Some(2)
        );

        // Each switch is independent and all start disabled.
        for id in ["webrtcLeak", "blockNotifications", "blockGeolocation"] {
            let tweak = find_tweak(id).unwrap();
            assert_eq!(tweak.category, "privacy");
            assert!(!tweak_enabled(&Dictionary::new(), tweak));
            assert!(tweak_enabled(&dict, tweak));
        }
    }

    #[test]
    fn every_tweak_id_is_unique_and_known() {
        let mut ids: Vec<&str> = TWEAKS.iter().map(|tweak| tweak.id).collect();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count);
        for tweak in TWEAKS {
            assert!(find_tweak(tweak.id).is_some());
            assert!(!tweak.keys.is_empty());
        }
    }

    #[test]
    fn backup_path_lives_in_the_config_folder() {
        let path = backup_path().expect("backup path");
        assert!(path.to_string_lossy().ends_with(".config/chromify/backup.plist"));
    }

    #[test]
    fn removed_tweaks_and_policies_are_gone() {
        for id in [
            "manifestV2",
            "keystone",
            "browserSignin",
            "passwordPrompts",
            "sideSearch",
            "ntpCards",
            "tabSearch",
        ] {
            assert!(find_tweak(id).is_none(), "{id} should not exist");
        }
        let keys: Vec<&str> = known_keys().collect();
        for removed in [
            "ExtensionManifestV2Availability",
            "UpdateDefault",
            "BrowserSignin",
            "PasswordManagerEnabled",
            "AutofillAddressEnabled",
            "SideSearchEnabled",
            "NTPCardsVisible",
            "TabSearchEnabled",
        ] {
            assert!(!keys.contains(&removed), "{removed} should not be written");
        }
    }

    #[test]
    fn ai_card_has_the_eight_explicit_policies_only() {
        let ai: Vec<&Tweak> = TWEAKS.iter().filter(|tweak| tweak.category == "ai").collect();
        assert_eq!(ai.len(), 8);
        for tweak in &ai {
            assert_eq!(tweak.keys.len(), 1, "AI tweaks stay one policy each");
        }
        let keys: Vec<&str> = ai.iter().flat_map(|tweak| tweak.keys.iter().map(|(key, _)| *key)).collect();
        assert!(!keys.contains(&"GenAiDefaultSettings"), "never set the blanket AI policy");
        for expected in [
            "AIModeSettings",
            "GeminiSettings",
            "GenAILocalFoundationalModelSettings",
            "HelpMeWriteSettings",
            "HistorySearchSettings",
            "TabCompareSettings",
            "CreateThemesSettings",
            "DevToolsGenAiSettings",
        ] {
            assert!(keys.contains(&expected), "missing {expected}");
        }
    }

    #[test]
    fn resource_modes_write_the_documented_policies_and_roll_back_to_off() {
        let mut dict = Dictionary::new();

        apply_resource_targets(&mut dict, ResourceMode::Auto);
        assert_eq!(
            dict.get("HighEfficiencyModeEnabled").and_then(Value::as_boolean),
            Some(true)
        );
        assert_eq!(
            dict.get("BatterySaverModeAvailability")
                .and_then(Value::as_signed_integer),
            Some(1)
        );
        assert_eq!(
            dict.get("NetworkPredictionOptions")
                .and_then(Value::as_signed_integer),
            Some(0)
        );
        assert!(!dict.contains_key("HighEfficiencyModeTimeBeforeDiscardInMinutes"));
        assert!(!dict.contains_key("IntensiveWakeUpThrottlingEnabled"));

        apply_resource_targets(&mut dict, ResourceMode::Eco);
        assert_eq!(
            dict.get("HighEfficiencyModeEnabled").and_then(Value::as_boolean),
            Some(true)
        );
        assert_eq!(
            dict.get("HighEfficiencyModeTimeBeforeDiscardInMinutes")
                .and_then(Value::as_signed_integer),
            Some(10)
        );
        assert_eq!(
            dict.get("BatterySaverModeAvailability")
                .and_then(Value::as_signed_integer),
            Some(2)
        );
        assert_eq!(
            dict.get("NetworkPredictionOptions")
                .and_then(Value::as_signed_integer),
            Some(2)
        );
        assert!(!dict.contains_key("IntensiveWakeUpThrottlingEnabled"));

        apply_resource_targets(&mut dict, ResourceMode::Max);
        assert_eq!(
            dict.get("HighEfficiencyModeEnabled").and_then(Value::as_boolean),
            Some(false)
        );
        assert_eq!(
            dict.get("BatterySaverModeAvailability")
                .and_then(Value::as_signed_integer),
            Some(0)
        );
        assert_eq!(
            dict.get("NetworkPredictionOptions")
                .and_then(Value::as_signed_integer),
            Some(0)
        );
        assert_eq!(
            dict.get("IntensiveWakeUpThrottlingEnabled")
                .and_then(Value::as_boolean),
            Some(false)
        );
        assert_eq!(
            dict.get("HardwareAccelerationModeEnabled")
                .and_then(Value::as_boolean),
            Some(true)
        );
        assert!(!dict.contains_key("HighEfficiencyModeTimeBeforeDiscardInMinutes"));

        // Off removes every resource key and leaves unrelated preferences alone.
        dict.insert(
            "SomeOtherKey".to_string(),
            Value::String("keep".to_string()),
        );
        apply_resource_targets(&mut dict, ResourceMode::Off);
        for key in RESOURCE_KEYS {
            assert!(!dict.contains_key(key), "{key} must be removed by off");
        }
        assert_eq!(
            dict.get("SomeOtherKey").and_then(Value::as_string),
            Some("keep")
        );

        // Each mode starts from the previous state without leaking keys.
        let modes = [
            ResourceMode::Off,
            ResourceMode::Auto,
            ResourceMode::Eco,
            ResourceMode::Max,
            ResourceMode::Off,
        ];
        for mode in modes {
            apply_resource_targets(&mut dict, mode);
            if mode == ResourceMode::Off {
                assert!(RESOURCE_KEYS.iter().all(|key| !dict.contains_key(*key)));
            } else {
                for (key, value) in resource_targets(mode) {
                    match value {
                        Some(value) => assert!(value.matches(dict.get(key).unwrap()), "{key}"),
                        None => assert!(!dict.contains_key(key), "{key}"),
                    }
                }
            }
        }
    }

    #[test]
    fn resource_mode_ids_serialize_for_the_frontend() {
        assert_eq!(serde_json::to_value(ResourceMode::Off).unwrap(), "off");
        assert_eq!(serde_json::to_value(ResourceMode::Auto).unwrap(), "auto");
        assert_eq!(serde_json::to_value(ResourceMode::Eco).unwrap(), "eco");
        assert_eq!(serde_json::to_value(ResourceMode::Max).unwrap(), "max");
        assert_eq!(ResourceMode::default(), ResourceMode::Off);
    }

    /// Live check against the real `com.google.Chrome` domain. Run explicitly
    /// with `cargo test live_roundtrip_all_tweaks -- --ignored`. It writes every
    /// tweak, verifies it reads back, then restores the backed-up baseline.
    #[test]
    #[ignore = "touches the real com.google.Chrome preferences domain"]
    fn live_roundtrip_all_tweaks() {
        let before = read_domain().expect("read domain");
        let baseline: Vec<(&'static str, Option<Value>)> =
            known_keys().map(|key| (key, before.get(key).cloned())).collect();

        ensure_backup().expect("policy backup");
        for tweak in TWEAKS {
            for (key, value) in tweak.keys {
                write_value(key, &value.to_plist()).expect("write policy");
            }
        }

        let applied = read_domain().expect("read applied domain");
        for tweak in TWEAKS {
            assert!(tweak_enabled(&applied, tweak), "tweak {} did not apply", tweak.id);
        }
        eprintln!("applied {} tweaks", TWEAKS.len());

        reset_policies().expect("reset policies");
        let after = read_domain().expect("read restored domain");
        for (key, value) in baseline {
            assert_eq!(after.get(key), value.as_ref(), "key {key} was not restored");
        }
        eprintln!("restored baseline for all tweaks");
    }

    /// Applies a small AI subset and leaves it in place so a test Chrome can
    /// be checked at chrome://policy. Clean up with `live_reset_domain`.
    #[test]
    #[ignore = "writes AI policies to the real com.google.Chrome domain"]
    fn live_apply_ai_subset() {
        ensure_backup().expect("policy backup");
        for id in ["aiMode", "gemini", "helpMeWrite"] {
            let tweak = find_tweak(id).expect("tweak");
            for (key, value) in tweak.keys {
                write_value(key, &value.to_plist()).expect("write policy");
            }
        }
        eprintln!("applied AI subset: AIModeSettings, GeminiSettings, HelpMeWriteSettings");
    }

    #[test]
    #[ignore = "clears every known key in the real com.google.Chrome domain"]
    fn live_reset_domain() {
        reset_policies().expect("reset policies");
        eprintln!("reset the real policy domain");
    }
}
