//! Status JSON untuk indikator top bar GNOME Shell.
//!
//! File: `~/.cache/muslim_widget_status.json`
//! Ekstensi `sholat-indicator@local` membaca file ini setiap detik.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use crate::paths;

/// Satu baris jadwal pada file status.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StatusRow {
    pub name: String,
    /// Jam sudah diformat sesuai opsi pemisah (`17.40` atau `17:40`).
    pub time: String,
    pub is_next: bool,
    pub wajib: bool,
}

/// Skema lengkap file status.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StatusFile {
    pub next_name: String,
    pub next_time: String,
    pub countdown: String,
    pub location: String,
    /// Tanggal Hijriah siap tampil (kosong bila disembunyikan).
    pub hijri_date: String,
    /// Opasitas panel dropdown top bar (0.0–1.0).
    pub popup_opacity: f64,
    /// Hari libur / event hari ini (untuk dropdown top bar).
    #[serde(default)]
    pub today_events: Vec<String>,
    pub all_times: Vec<StatusRow>,
}

/// `~/.cache/muslim_widget_status.json`
pub fn path() -> PathBuf {
    paths::cache_file("muslim_widget_status.json")
}

/// Tulis status secara atomik (tmp + rename). Mengembalikan `true` bila isi
/// file berubah dan benar-benar ditulis ulang.
pub fn write_status(status: &StatusFile) -> bool {
    let path = path();
    let Ok(json) = serde_json::to_string_pretty(status) else {
        return false;
    };
    if fs::read_to_string(&path).ok().as_deref() == Some(json.as_str()) {
        return false;
    }
    let Some(parent) = path.parent() else {
        return false;
    };
    if fs::create_dir_all(parent).is_err() {
        return false;
    }
    let tmp = path.with_extension("json.tmp");
    if fs::write(&tmp, &json).is_err() {
        return false;
    }
    fs::rename(&tmp, &path).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_path_in_home_cache() {
        assert_eq!(path().file_name().and_then(|s| s.to_str()), Some("muslim_widget_status.json"));
        #[cfg(target_os = "linux")]
        assert!(path().ends_with(".cache/muslim_widget_status.json"));
    }

    #[test]
    fn serializes_required_fields() {
        let s = StatusFile {
            next_name: "Maghrib".to_string(),
            next_time: "18.11".to_string(),
            countdown: "01:02:03".to_string(),
            location: "Palembang, Sumatera Selatan".to_string(),
            hijri_date: "12 Rajab 1448 H".to_string(),
            popup_opacity: 0.92,
            today_events: vec!["Hari Raya Natal".to_string()],
            all_times: vec![StatusRow {
                name: "Maghrib".to_string(),
                time: "18.11".to_string(),
                is_next: true,
                wajib: true,
            }],
        };
        let v: serde_json::Value = serde_json::to_value(&s).unwrap();
        assert_eq!(v["next_name"], "Maghrib");
        assert_eq!(v["next_time"], "18.11");
        assert_eq!(v["countdown"], "01:02:03");
        assert_eq!(v["location"], "Palembang, Sumatera Selatan");
        assert_eq!(v["hijri_date"], "12 Rajab 1448 H");
        assert_eq!(v["popup_opacity"], 0.92);
        assert_eq!(v["today_events"][0], "Hari Raya Natal");
        assert_eq!(v["all_times"][0]["name"], "Maghrib");
        assert_eq!(v["all_times"][0]["is_next"], true);
        assert_eq!(v["all_times"][0]["wajib"], true);
    }
}
