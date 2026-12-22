//! Notifikasi desktop untuk sholat wajib (Subuh, Dzuhur, Ashar, Maghrib, Isya).
//!
//! - Pengingat sebelum adzan (default 10 menit, bisa diubah/dimatikan).
//! - Notifikasi tepat waktu sholat (bisa dimatikan).
//! - Deduplikasi persisten dengan kunci `tanggal + nama_sholat + jenis_notif`
//!   di `~/.cache/sholat_widget_notified.json`, sehingga notifikasi tidak
//!   pernah terkirim dua kali untuk kejadian yang sama.
//! - Pengiriman memakai `notify-rust`; jika gagal, fallback ke `notify-send`.

use crate::config::{format_hhmm_sep, Config};
use crate::hisab::PrayerTimes;
use chrono::{DateTime, Days, Local, Timelike};
use notify_rust::{Notification, Timeout};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const APP_NAME: &str = "Jadwal Sholat";
const APP_ICON: &str = "preferences-system-time";

/// Path penyimpanan deduplikasi notifikasi.
pub fn store_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home)
        .join(".cache")
        .join("sholat_widget_notified.json")
}

/// Kumpulan kunci notifikasi yang sudah pernah dikirim.
#[derive(Debug, Clone)]
pub struct NotifiedStore {
    path: PathBuf,
    /// Tanggal lokal hari ini (`YYYY-MM-DD`), dipakai untuk memangkas kunci lama.
    today: String,
    keys: HashSet<String>,
}

impl NotifiedStore {
    /// Muat dari path default berdasarkan tanggal hari ini.
    pub fn load_for(today: &str) -> Self {
        Self::load_from(store_path(), today)
    }

    pub fn load_from(path: PathBuf, today: &str) -> Self {
        let raw = fs::read_to_string(&path).ok();
        let keys_list: Vec<String> = raw
            .and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok())
            .unwrap_or_default();
        let mut store = NotifiedStore {
            path,
            today: today.to_string(),
            keys: keys_list.into_iter().collect(),
        };
        store.prune();
        store
    }

    /// Pastikan store mengikuti pergantian hari; kunci tanggal lampau dibuang,
    /// kunci hari ini & besok (mis. pengingat Subuh besok) dipertahankan.
    pub fn ensure_day(&mut self, today: &str) {
        if self.today == today {
            return;
        }
        self.today = today.to_string();
        if self.prune() {
            self.save();
        }
    }

    fn prune(&mut self) -> bool {
        let before = self.keys.len();
        let today = self.today.clone();
        self.keys.retain(|k| {
            k.split('|')
                .next()
                .map(|day| day >= today.as_str())
                .unwrap_or(false)
        });
        before != self.keys.len()
    }

    pub fn contains(&self, key: &str) -> bool {
        self.keys.contains(key)
    }

    pub fn insert(&mut self, key: String) {
        self.keys.insert(key);
    }

    pub fn save(&self) {
        let Some(parent) = self.path.parent() else {
            return;
        };
        if fs::create_dir_all(parent).is_err() {
            return;
        }
        let mut list: Vec<&String> = self.keys.iter().collect();
        list.sort();
        let Ok(json) = serde_json::to_string_pretty(&list) else {
            return;
        };
        let tmp = self.path.with_extension("json.tmp");
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, &self.path);
        }
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.keys.len()
    }
}

/// Kirim satu notifikasi desktop; fallback ke `notify-send` bila `notify-rust`
/// gagal (mis. DBus tidak tersedia untuk crate tersebut).
pub fn send(summary: &str, body: &str) -> bool {
    let result = Notification::new()
        .summary(summary)
        .body(body)
        .appname(APP_NAME)
        .icon(APP_ICON)
        .timeout(Timeout::Milliseconds(10_000))
        .show();
    if result.is_ok() {
        return true;
    }
    match Command::new("notify-send")
        .args([
            "-a",
            APP_NAME,
            "-i",
            APP_ICON,
            "-t",
            "10000",
            summary,
            body,
        ])
        .status()
    {
        Ok(s) => s.success(),
        Err(_) => false,
    }
}

/// Notifikasi uji coba (dipanggil dari Pengaturan atau `--test-notification`).
pub fn send_test() -> bool {
    send(
        "Jadwal Sholat — Uji Notifikasi",
        "Notifikasi berfungsi. Pengingat sebelum adzan & notifikasi tepat waktu sholat akan muncul seperti ini.",
    )
}

/// Notifikasi pengingat sebelum waktu sholat.
pub fn send_before(name: &str, minutes_left: i64, time_str: &str) -> bool {
    let summary = format!("Pengingat: {name} {minutes_left} menit lagi");
    let body = format!(
        "Waktu sholat {name} pukul {time_str} akan tiba dalam {minutes_left} menit. Bersiaplah untuk menunaikan sholat."
    );
    send(&summary, &body)
}

/// Notifikasi tepat saat masuk waktu sholat.
pub fn send_at_time(name: &str, time_str: &str) -> bool {
    let summary = format!("Waktu {name} telah tiba");
    let body = format!("Sudah masuk waktu sholat {name} pukul {time_str}. Mari tinggalkan sejenak aktivitas untuk sholat.");
    send(&summary, &body)
}

/// Periksa jadwal & kirim notifikasi yang jatuh tempo pada tick ini.
///
/// - Pengingat sebelum: `0 < sisa_detik <= menit_pengingat * 60`.
/// - Tepat waktu: `0 <= lewat_detik < 180` (toleransi 3 menit).
/// - Setiap kejadian hanya dikirim sekali per `tanggal|nama|jenis`.
/// - Menyertakan pengingat Subuh hari berikutnya agar tetap berbunyi setelah Isya.
pub fn check_and_fire(
    cfg: &Config,
    times: &PrayerTimes,
    now: &DateTime<Local>,
    store: &mut NotifiedStore,
) -> usize {
    let today = now.date_naive();
    let today_str = today.format("%Y-%m-%d").to_string();
    store.ensure_day(&today_str);

    let now_epoch = now.timestamp();
    let midnight_epoch = now_epoch - now.num_seconds_from_midnight() as i64;
    let sep = cfg.time_separator;
    let mut sent = 0usize;
    let mut changed = false;

    let before_secs = cfg.notify_before_minutes.clamp(1, 120) * 60;

    // (tanggal, nama, jam lokal desimal, epoch target)
    let mut events: Vec<(String, &'static str, f64, i64)> = Vec::new();
    let tomorrow = today.checked_add_days(Days::new(1));
    for (name, hours) in times.wajib() {
        let target = midnight_epoch + (hours * 3600.0).round() as i64;
        events.push((today_str.clone(), name, hours, target));
    }
    if let Some(tmr) = tomorrow {
        events.push((
            tmr.format("%Y-%m-%d").to_string(),
            "Subuh",
            times.subuh,
            midnight_epoch + 86_400 + (times.subuh * 3600.0).round() as i64,
        ));
    }

    for (day, name, hours, target) in events {
        let secs_to = target - now_epoch;

        // 1) Pengingat sebelum adzan.
        if cfg.notify_before_enabled && secs_to > 0 && secs_to <= before_secs {
            let key = format!("{day}|{name}|before");
            if !store.contains(&key) {
                let minutes_left = ((secs_to + 59) / 60).max(1);
                let time_str = format_hhmm_sep(hours, sep);
                if send_before(name, minutes_left, &time_str) {
                    store.insert(key);
                    changed = true;
                    sent += 1;
                }
            }
        }

        // 2) Tepat masuk waktu sholat (hanya untuk jadwal hari ini).
        if cfg.notify_at_time && day == today_str {
            let secs_since = -secs_to;
            if (0..180).contains(&secs_since) {
                let key = format!("{day}|{name}|at");
                if !store.contains(&key) {
                    let time_str = format_hhmm_sep(hours, sep);
                    if send_at_time(name, &time_str) {
                        store.insert(key);
                        changed = true;
                        sent += 1;
                    }
                }
            }
        }
    }

    if changed {
        store.save();
    }
    sent
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("sholat-notified-test-{tag}-{nanos}.json"))
    }

    #[test]
    fn store_roundtrip_and_prune() {
        let path = temp_path("roundtrip");
        let mut store = NotifiedStore::load_from(path.clone(), "2026-12-22");
        store.insert("2026-12-21|Subuh|before".into());
        store.insert("2026-12-22|Dzuhur|at".into());
        store.insert("2026-12-23|Subuh|before".into());
        store.save();
        assert_eq!(store.len(), 3);

        // Muat ulang di hari yang sama: kunci lampau dipangkas.
        let store2 = NotifiedStore::load_from(path.clone(), "2026-12-22");
        assert_eq!(store2.len(), 2);
        assert!(store2.contains("2026-12-22|Dzuhur|at"));
        assert!(store2.contains("2026-12-23|Subuh|before"));
        assert!(!store2.contains("2026-12-21|Subuh|before"));

        // Ganti hari: kunci tanggal lampau hilang, kunci hari baru tersisa.
        let mut store3 = store2;
        store3.ensure_day("2026-12-23");
        assert_eq!(store3.len(), 1);
        assert!(store3.contains("2026-12-23|Subuh|before"));
        assert!(!store3.contains("2026-12-22|Dzuhur|at"));
        store3.ensure_day("2026-12-24");
        assert_eq!(store3.len(), 0);

        let _ = fs::remove_file(path);
    }

    #[test]
    fn store_path_in_home_cache() {
        assert!(store_path().ends_with(".cache/sholat_widget_notified.json"));
    }
}
