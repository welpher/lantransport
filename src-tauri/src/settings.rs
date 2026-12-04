use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Legacy single-folder field, migrated into `shares` on load.
    pub root: Option<String>,
    pub shares: Vec<String>,
    /// The title above the share page listing. Empty means the computer name.
    pub share_title: String,
    pub port: u16,
    pub password: Option<String>,
    pub auto_start: bool,
    pub minimize_to_tray: bool,
    pub allow_uploads: bool,
    /// The share page may read and write the one clipboard slot. On by default:
    /// it is empty until someone pastes, and copying empties it again.
    pub allow_clipboard: bool,
    pub upload_key: String,
    pub max_upload_mb: u32,
    pub locale: String,
    /// `auto` follows the OS, otherwise `light` or `dark`.
    pub theme: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            root: None,
            shares: Vec::new(),
            share_title: String::new(),
            port: 8787,
            password: None,
            auto_start: false,
            minimize_to_tray: true,
            allow_uploads: false,
            allow_clipboard: true,
            upload_key: String::new(),
            max_upload_mb: 4096,
            locale: "auto".into(),
            theme: "auto".into(),
        }
    }
}

impl Settings {
    pub fn file(app: &AppHandle) -> Option<PathBuf> {
        app.path()
            .app_config_dir()
            .ok()
            .map(|dir| dir.join("settings.json"))
    }

    pub fn load(app: &AppHandle) -> Self {
        let Some(path) = Self::file(app) else {
            return Self::default();
        };
        let mut settings: Self = fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        if settings.shares.is_empty()
            && let Some(root) = settings.root.take()
        {
            settings.shares.push(root);
        }
        settings.root = None;
        settings.theme = normalize_theme(&settings.theme);
        settings.share_title = normalize_share_title(&settings.share_title);
        if settings.locale != "auto" {
            settings.locale = crate::server::i18n::normalize(&settings.locale)
                .unwrap_or("en")
                .to_string();
        }
        settings
    }

    pub fn save(&self, app: &AppHandle) -> Result<(), String> {
        let path = Self::file(app).ok_or_else(|| "no config directory".to_string())?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|error| error.to_string())?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|error| error.to_string())?;
        let temp = path.with_extension("json.tmp");
        fs::write(&temp, text).map_err(|error| error.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&temp, fs::Permissions::from_mode(0o600));
        }
        fs::rename(&temp, &path).map_err(|error| error.to_string())
    }
}

/// Only three values are meaningful; anything else falls back to following the system.
pub fn normalize_theme(value: &str) -> String {
    match value {
        "light" | "dark" => value.to_string(),
        _ => "auto".into(),
    }
}

/// Trim and cap the title; an empty value means "use the computer name".
pub fn normalize_share_title(value: &str) -> String {
    value.trim().chars().take(40).collect()
}

/// A short, easy-to-type key: no 0/o/1/l/i, ten characters.
pub fn generate_key() -> String {
    use std::hash::{BuildHasher, Hasher};
    use std::time::{SystemTime, UNIX_EPOCH};
    const ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
    let mut key = String::with_capacity(10);
    for index in 0..10usize {
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        hasher.write_usize(index);
        hasher.write_u128(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |duration| duration.as_nanos()),
        );
        key.push(ALPHABET[(hasher.finish() % ALPHABET.len() as u64) as usize] as char);
    }
    key
}

#[cfg(test)]
mod tests {
    use super::{normalize_share_title, normalize_theme};

    #[test]
    fn normalizes_theme_values() {
        assert_eq!(normalize_theme("auto"), "auto");
        assert_eq!(normalize_theme("light"), "light");
        assert_eq!(normalize_theme("dark"), "dark");
        assert_eq!(normalize_theme("Dark"), "auto");
        assert_eq!(normalize_theme(""), "auto");
    }

    #[test]
    fn share_titles_are_trimmed_and_capped() {
        assert_eq!(normalize_share_title("  张三的分享页  "), "张三的分享页");
        assert_eq!(normalize_share_title("   "), "");
        assert_eq!(normalize_share_title(&"x".repeat(60)).chars().count(), 40);
    }
}
