//! Lokasi file konfigurasi & cache yang mengikuti standar setiap OS.
//!
//! - Linux/BSD: `~/.config/muslim-widget/config.json` dan `~/.cache/muslim_widget_*.json`
//!   (menghormati `XDG_CONFIG_HOME` / `XDG_CACHE_HOME`).
//! - macOS: `~/Library/Application Support/muslim-widget/config.json` dan
//!   `~/Library/Caches/muslim_widget_*.json`.
//! - Windows: `%APPDATA%\muslim-widget\config.json` dan
//!   `%LOCALAPPDATA%\muslim_widget_*.json`.
//!
//! Environment `MUSLIM_WIDGET_CONFIG_DIR` / `MUSLIM_WIDGET_CACHE_DIR` dapat
//! dipakai untuk menimpa lokasi (berguna untuk testing atau mode portable).

use std::path::PathBuf;

/// Direktori konfigurasi aplikasi (`.../muslim-widget`).
pub fn config_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("MUSLIM_WIDGET_CONFIG_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("muslim-widget")
}

/// File konfigurasi utama (`config.json`).
pub fn config_file() -> PathBuf {
    config_dir().join("config.json")
}

/// Direktori cache aplikasi.
pub fn cache_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("MUSLIM_WIDGET_CACHE_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    dirs::cache_dir().unwrap_or_else(|| PathBuf::from("."))
}

/// File cache dengan nama tertentu di dalam [`cache_dir`].
pub fn cache_file(name: &str) -> PathBuf {
    cache_dir().join(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_file_ends_with_app_dir_and_name() {
        let p = config_file();
        assert_eq!(p.file_name().and_then(|s| s.to_str()), Some("config.json"));
        assert_eq!(
            p.parent().and_then(|s| s.file_name()).and_then(|s| s.to_str()),
            Some("muslim-widget")
        );
    }

    #[test]
    fn cache_file_uses_cache_dir() {
        let p = cache_file("muslim_widget_status.json");
        assert_eq!(
            p.file_name().and_then(|s| s.to_str()),
            Some("muslim_widget_status.json")
        );
        assert_eq!(p.parent(), Some(cache_dir().as_path()));
    }
}
