use std::process::Command;

/// Returns the user's macOS locale, e.g. `ru_RU` or `en_US`.
/// The frontend owns the mapping to a supported interface language.
pub fn read_system_locale() -> String {
    if let Some(value) = read_defaults_locale("AppleLocale") {
        return value;
    }

    if let Ok(value) = std::env::var("LANG") {
        let cleaned = clean_locale(&value);
        if !cleaned.is_empty() {
            return cleaned;
        }
    }

    "en_US".to_string()
}

fn read_defaults_locale(key: &str) -> Option<String> {
    let output = Command::new("defaults")
        .args(["read", "-g", key])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let cleaned = clean_locale(&String::from_utf8_lossy(&output.stdout));
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

fn clean_locale(raw: &str) -> String {
    raw.trim()
        .trim_matches('"')
        .split('.')
        .next()
        .unwrap_or_default()
        .trim()
        .to_string()
}

#[tauri::command]
pub fn system_locale() -> String {
    read_system_locale()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_quotes_and_encoding_suffix() {
        assert_eq!(clean_locale("\"ru_RU.UTF-8\"\n"), "ru_RU");
        assert_eq!(clean_locale("en_US"), "en_US");
        assert_eq!(clean_locale("  \"fr_FR\"  "), "fr_FR");
    }

    #[test]
    fn always_returns_a_non_empty_locale() {
        assert!(!read_system_locale().is_empty());
    }
}
