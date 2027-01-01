//! Konfigurasi pengguna: disimpan di `~/.config/muslim-widget/config.json`.
//!
//! Semua field memakai `#[serde(default)]` agar file config lama / tidak lengkap
//! tetap bisa dibaca dan field baru otomatis memakai nilai default Kemenag RI.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use crate::paths;

/// Mazhab/koreksi Ashar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AsharMethod {
    /// Syafi'i: bayangan = tinggi benda + bayangan Dzuhur (1×).
    Syafii,
    /// Hanafi: bayangan = 2× tinggi benda + bayangan Dzuhur.
    Hanafi,
}

impl AsharMethod {
    pub const LABELS: [&'static str; 2] = ["Syafi'i (1× bayangan)", "Hanafi (2× bayangan)"];

    pub fn index(self) -> u32 {
        match self {
            AsharMethod::Syafii => 0,
            AsharMethod::Hanafi => 1,
        }
    }

    pub fn from_index(i: u32) -> Self {
        match i {
            1 => AsharMethod::Hanafi,
            _ => AsharMethod::Syafii,
        }
    }
}

/// Sumber lokasi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocationMode {
    /// Deteksi otomatis via ip-api.com (dengan cache 1 jam + fallback).
    Auto,
    /// Koordinat manual dari pengaturan.
    Manual,
}

impl LocationMode {
    pub const LABELS: [&'static str; 2] = ["Otomatis (IP Geolocation)", "Manual"];

    pub fn index(self) -> u32 {
        match self {
            LocationMode::Auto => 0,
            LocationMode::Manual => 1,
        }
    }

    pub fn from_index(i: u32) -> Self {
        match i {
            1 => LocationMode::Manual,
            _ => LocationMode::Auto,
        }
    }
}

/// Posisi preset widget di layar (relatif terhadap workarea, bukan top bar).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetPosition {
    TopRight,
    TopLeft,
    MiddleRight,
    Center,
    MiddleLeft,
    BottomRight,
    BottomLeft,
}

impl WidgetPosition {
    pub const LABELS: [&'static str; 7] = [
        "Kanan Atas",
        "Kiri Atas",
        "Kanan Tengah",
        "Tengah",
        "Kiri Tengah",
        "Kanan Bawah",
        "Kiri Bawah",
    ];

    pub fn index(self) -> u32 {
        match self {
            WidgetPosition::TopRight => 0,
            WidgetPosition::TopLeft => 1,
            WidgetPosition::MiddleRight => 2,
            WidgetPosition::Center => 3,
            WidgetPosition::MiddleLeft => 4,
            WidgetPosition::BottomRight => 5,
            WidgetPosition::BottomLeft => 6,
        }
    }

    pub fn from_index(i: u32) -> Self {
        match i {
            0 => WidgetPosition::TopRight,
            1 => WidgetPosition::TopLeft,
            2 => WidgetPosition::MiddleRight,
            3 => WidgetPosition::Center,
            4 => WidgetPosition::MiddleLeft,
            5 => WidgetPosition::BottomRight,
            6 => WidgetPosition::BottomLeft,
            _ => WidgetPosition::TopRight,
        }
    }
}

/// Pemisah jam pada teks top bar & file status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeSeparator {
    /// `17.40` (default)
    Dot,
    /// `17:40`
    Colon,
}

impl TimeSeparator {
    pub const LABELS: [&'static str; 2] = ["17.40 (titik)", "17:40 (titik dua)"];

    pub fn index(self) -> u32 {
        match self {
            TimeSeparator::Dot => 0,
            TimeSeparator::Colon => 1,
        }
    }

    pub fn from_index(i: u32) -> Self {
        match i {
            1 => TimeSeparator::Colon,
            _ => TimeSeparator::Dot,
        }
    }

    pub fn ch(self) -> char {
        match self {
            TimeSeparator::Dot => '.',
            TimeSeparator::Colon => ':',
        }
    }
}

/// Koordinat lokasi manual.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ManualLocation {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub elevation_m: f64,
}

impl Default for ManualLocation {
    fn default() -> Self {
        ManualLocation {
            name: "Baturaja Timur".to_string(),
            lat: -4.12,
            lon: 104.17,
            elevation_m: 50.0,
        }
    }
}

/// Koreksi menit manual untuk masing-masing waktu (integer, -15..+15).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct PrayerOffsets {
    pub imsak: i32,
    pub subuh: i32,
    pub terbit: i32,
    pub syuruq: i32,
    pub dzuhur: i32,
    pub ashar: i32,
    pub maghrib: i32,
    pub isya: i32,
}

impl Default for PrayerOffsets {
    fn default() -> Self {
        PrayerOffsets {
            imsak: 0,
            subuh: 0,
            terbit: 0,
            syuruq: 0,
            dzuhur: 0,
            ashar: 0,
            maghrib: 0,
            isya: 0,
        }
    }
}

impl PrayerOffsets {
    /// Urutan: Imsak, Subuh, Terbit, Syuruq, Dzuhur, Ashar, Maghrib, Isya.
    pub fn to_hours(self) -> [f64; 8] {
        [
            self.imsak as f64 / 60.0,
            self.subuh as f64 / 60.0,
            self.terbit as f64 / 60.0,
            self.syuruq as f64 / 60.0,
            self.dzuhur as f64 / 60.0,
            self.ashar as f64 / 60.0,
            self.maghrib as f64 / 60.0,
            self.isya as f64 / 60.0,
        ]
    }

    pub fn get(&self, idx: usize) -> i32 {
        match idx {
            0 => self.imsak,
            1 => self.subuh,
            2 => self.terbit,
            3 => self.syuruq,
            4 => self.dzuhur,
            5 => self.ashar,
            6 => self.maghrib,
            _ => self.isya,
        }
    }

    pub fn set(&mut self, idx: usize, v: i32) {
        match idx {
            0 => self.imsak = v,
            1 => self.subuh = v,
            2 => self.terbit = v,
            3 => self.syuruq = v,
            4 => self.dzuhur = v,
            5 => self.ashar = v,
            6 => self.maghrib = v,
            _ => self.isya = v,
        }
    }
}

/// Seluruh konfigurasi aplikasi.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    // ── Metode & koreksi ────────────────────────────────────────
    pub ashar_method: AsharMethod,
    pub offsets: PrayerOffsets,
    /// Sudut Subuh (derajat, negatif di bawah ufuk). Default Kemenag: -20.0.
    pub subuh_angle: f64,
    /// Sudut Isya (derajat, negatif di bawah ufuk). Default Kemenag: -18.0.
    pub isya_angle: f64,
    pub location_mode: LocationMode,
    pub manual_location: ManualLocation,

    // ── Kalender, hari libur & Google Calendar (Gmail) ──────────
    /// Tampilkan hari libur nasional Indonesia di kalender widget.
    pub show_holidays: bool,
    /// Tampilkan daftar agenda (hari libur + event) di bawah kalender.
    pub show_agenda: bool,
    /// Aktifkan sinkronisasi event dari Google Calendar/Gmail (URL iCal/ICS).
    pub gcal_enabled: bool,
    /// URL rahasia iCal Google Calendar (atau URL ICS publik).
    pub gcal_ics_url: String,

    // ── Notifikasi ──────────────────────────────────────────────
    pub notify_before_enabled: bool,
    pub notify_before_minutes: i64,
    pub notify_at_time: bool,

    // ── Tampilan & gaya ─────────────────────────────────────────
    /// Tampilkan judul "Jadwal Salat" di widget.
    pub show_title: bool,
    /// Tampilkan tanggal Hijriah (widget + dropdown top bar).
    pub show_hijri: bool,
    /// Tampilkan kalender Hijriah + Masehi satu bulan di widget.
    pub show_calendar: bool,
    /// Tampilkan kotak hitung mundur "Menuju <sholat>" di widget.
    pub show_countdown: bool,
    /// Koreksi hari Hijriah (-2..=+2).
    pub hijri_offset_days: i32,
    /// Opasitas background card (0.0 = transparan, 1.0 = solid).
    pub opacity: f64,
    /// Opasitas panel dropdown top bar GNOME (0.0 = transparan, 1.0 = solid).
    pub popup_opacity: f64,
    pub bg_color: String,
    pub text_color: String,
    pub accent_color: String,
    pub border_radius: f64,
    pub padding: f64,
    pub font_scale: f64,

    // ── Posisi & top bar ────────────────────────────────────────
    pub position: WidgetPosition,
    pub margin_x: i32,
    pub margin_y: i32,
    pub time_separator: TimeSeparator,
    /// Tampilkan widget di desktop (matikan = hanya top bar + notifikasi).
    pub show_widget: bool,
    /// Posisi hasil geser manual yang disimpan (None = preset + margin).
    pub widget_x: Option<i32>,
    pub widget_y: Option<i32>,
    pub show_imsak: bool,
    pub show_terbit: bool,
    pub show_syuruq: bool,

    // ── Update ──────────────────────────────────────────────────
    /// Periksa rilis baru di GitHub secara berkala & kirim notifikasi.
    pub check_updates: bool,
    /// Unduh & pasang update secara otomatis saat versi baru tersedia.
    pub auto_update: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            ashar_method: AsharMethod::Syafii,
            offsets: PrayerOffsets::default(),
            subuh_angle: -20.0,
            isya_angle: -18.0,
            location_mode: LocationMode::Auto,
            manual_location: ManualLocation::default(),

            show_holidays: true,
            show_agenda: true,
            gcal_enabled: false,
            gcal_ics_url: String::new(),

            notify_before_enabled: true,
            notify_before_minutes: 10,
            notify_at_time: true,

            show_title: true,
            show_hijri: true,
            show_calendar: true,
            show_countdown: true,
            hijri_offset_days: 0,
            opacity: 0.84,
            popup_opacity: 0.92,
            bg_color: "#0f172a".to_string(),
            text_color: "#e2e8f0".to_string(),
            accent_color: "#38bdf8".to_string(),
            border_radius: 16.0,
            padding: 14.0,
            font_scale: 1.0,

            position: WidgetPosition::TopRight,
            margin_x: 24,
            margin_y: 24,
            time_separator: TimeSeparator::Colon,
            show_widget: true,
            widget_x: None,
            widget_y: None,
            show_imsak: true,
            show_terbit: true,
            show_syuruq: true,

            check_updates: true,
            auto_update: false,
        }
    }
}

/// Normalisasi warna hex menjadi `#rrggbb` huruf kecil; `None` bila tidak valid.
pub fn normalize_hex(input: &str) -> Option<String> {
    let s = input.trim();
    let hex = s.strip_prefix('#')?;
    let lower = hex.to_ascii_lowercase();
    match lower.len() {
        3 => {
            if !lower.chars().all(|c| c.is_ascii_hexdigit()) {
                return None;
            }
            let mut out = String::from("#");
            for c in lower.chars() {
                out.push(c);
                out.push(c);
            }
            Some(out)
        }
        6 => {
            if !lower.chars().all(|c| c.is_ascii_hexdigit()) {
                return None;
            }
            Some(format!("#{lower}"))
        }
        _ => None,
    }
}

impl Config {
    pub fn path() -> PathBuf {
        paths::config_file()
    }

    /// Muat config dari disk; jika belum ada / rusak, kembalikan default.
    pub fn load() -> Config {
        let mut cfg = fs::read_to_string(Self::path())
            .ok()
            .and_then(|raw| serde_json::from_str::<Config>(&raw).ok())
            .unwrap_or_default();
        cfg.sanitize();
        cfg
    }

    /// Simpan config secara atomik (tulis file sementara lalu rename).
    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json)?;
        fs::rename(&tmp, &path)?;
        Ok(())
    }

    /// Pastikan semua nilai berada di rentang aman dan warna valid.
    pub fn sanitize(&mut self) {
        for i in 0..8 {
            let v = self.offsets.get(i).clamp(-60, 60);
            self.offsets.set(i, v);
        }
        if !self.subuh_angle.is_finite() {
            self.subuh_angle = -20.0;
        }
        self.subuh_angle = self.subuh_angle.clamp(-30.0, -5.0);
        if !self.isya_angle.is_finite() {
            self.isya_angle = -18.0;
        }
        self.isya_angle = self.isya_angle.clamp(-30.0, -5.0);

        self.manual_location.name = self.manual_location.name.trim().to_string();
        if self.manual_location.name.is_empty() {
            self.manual_location.name = "Lokasi Manual".to_string();
        }
        if !self.manual_location.lat.is_finite() {
            self.manual_location.lat = -4.12;
        }
        if !self.manual_location.lon.is_finite() {
            self.manual_location.lon = 104.17;
        }
        if !self.manual_location.elevation_m.is_finite() {
            self.manual_location.elevation_m = 50.0;
        }
        self.manual_location.lat = self.manual_location.lat.clamp(-90.0, 90.0);
        self.manual_location.lon = self.manual_location.lon.clamp(-180.0, 180.0);
        self.manual_location.elevation_m = self.manual_location.elevation_m.clamp(-500.0, 5000.0);

        self.gcal_ics_url = self.gcal_ics_url.trim().to_string();
        if self.gcal_ics_url.len() > 2048 {
            self.gcal_ics_url.truncate(2048);
        }
        self.notify_before_minutes = self.notify_before_minutes.clamp(1, 120);

        if !self.opacity.is_finite() {
            self.opacity = 0.84;
        }
        self.opacity = self.opacity.clamp(0.0, 1.0);
        if !self.popup_opacity.is_finite() {
            self.popup_opacity = 0.92;
        }
        self.popup_opacity = self.popup_opacity.clamp(0.0, 1.0);
        self.hijri_offset_days = self.hijri_offset_days.clamp(-2, 2);
        self.bg_color = normalize_hex(&self.bg_color).unwrap_or_else(|| "#0f172a".to_string());
        self.text_color =
            normalize_hex(&self.text_color).unwrap_or_else(|| "#e2e8f0".to_string());
        self.accent_color =
            normalize_hex(&self.accent_color).unwrap_or_else(|| "#38bdf8".to_string());
        if !self.border_radius.is_finite() {
            self.border_radius = 16.0;
        }
        self.border_radius = self.border_radius.clamp(0.0, 40.0);
        if !self.padding.is_finite() {
            self.padding = 14.0;
        }
        self.padding = self.padding.clamp(4.0, 32.0);
        if !self.font_scale.is_finite() {
            self.font_scale = 1.0;
        }
        self.font_scale = self.font_scale.clamp(0.75, 1.5);

        self.margin_x = self.margin_x.clamp(0, 2000);
        self.margin_y = self.margin_y.clamp(0, 2000);
        match (self.widget_x, self.widget_y) {
            (Some(x), Some(y)) => {
                self.widget_x = Some(x.clamp(-20_000, 20_000));
                self.widget_y = Some(y.clamp(-20_000, 20_000));
            }
            _ => {
                self.widget_x = None;
                self.widget_y = None;
            }
        }
        if !self.check_updates {
            self.auto_update = false;
        }
    }

    /// Reset bagian metode & koreksi (termasuk lokasi) ke default Kemenag RI.
    /// Pengaturan tampilan dan notifikasi tidak diubah.
    pub fn reset_kemenag_defaults(&mut self) {
        let d = Config::default();
        self.ashar_method = d.ashar_method;
        self.offsets = d.offsets;
        self.subuh_angle = d.subuh_angle;
        self.isya_angle = d.isya_angle;
        self.location_mode = d.location_mode;
        self.manual_location = d.manual_location;
    }
}

/// Format jam desimal menjadi `HH<sep>MM` (dibulatkan ke menit terdekat).
pub fn format_hhmm_sep(hours: f64, sep: TimeSeparator) -> String {
    let total = (hours * 60.0).round() as i64;
    let m = total.rem_euclid(24 * 60);
    format!("{:02}{}{:02}", m / 60, sep.ch(), m % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_kemenag() {
        let c = Config::default();
        assert_eq!(c.ashar_method, AsharMethod::Syafii);
        assert_eq!(c.subuh_angle, -20.0);
        assert_eq!(c.isya_angle, -18.0);
        assert_eq!(c.location_mode, LocationMode::Auto);
        assert_eq!(c.offsets.to_hours(), [0.0; 8]);
        assert!(c.notify_before_enabled);
        assert_eq!(c.notify_before_minutes, 10);
        assert!(c.notify_at_time);
        assert_eq!(c.time_separator, TimeSeparator::Colon);
        assert_eq!(c.position, WidgetPosition::TopRight);
        assert_eq!(c.opacity, 0.84);
        assert_eq!(c.border_radius, 16.0);
        assert!(c.show_imsak && c.show_terbit && c.show_syuruq);
        assert!(c.show_widget);
        assert!(c.show_title && c.show_hijri && c.show_calendar && c.show_countdown);
        assert!(c.show_holidays && c.show_agenda);
        assert!(!c.gcal_enabled && c.gcal_ics_url.is_empty());
        assert_eq!(c.hijri_offset_days, 0);
        assert_eq!(c.popup_opacity, 0.92);
        assert!(c.widget_x.is_none() && c.widget_y.is_none());
    }

    #[test]
    fn missing_fields_fall_back_to_default() {
        let c: Config = serde_json::from_str(r#"{"opacity":0.5,"offsets":{"subuh":3}}"#).unwrap();
        assert_eq!(c.opacity, 0.5);
        assert_eq!(c.offsets.subuh, 3);
        assert_eq!(c.offsets.dzuhur, 0);
        assert_eq!(c.accent_color, "#38bdf8");
        assert_eq!(c.ashar_method, AsharMethod::Syafii);
        assert!(c.show_title && c.show_hijri && c.show_calendar && c.show_countdown);
        assert!(c.show_holidays && c.show_agenda);
        assert!(!c.gcal_enabled && c.gcal_ics_url.is_empty());
        assert_eq!(c.popup_opacity, 0.92);
    }

    #[test]
    fn sanitize_clamps_values() {
        let mut c = Config::default();
        c.opacity = 5.0;
        c.border_radius = -3.0;
        c.font_scale = 9.0;
        c.offsets.subuh = 999;
        c.subuh_angle = -99.0;
        c.notify_before_minutes = 0;
        c.bg_color = "bukan-warna".to_string();
        c.manual_location.lat = 500.0;
        c.sanitize();
        assert_eq!(c.opacity, 1.0);
        assert_eq!(c.border_radius, 0.0);
        assert_eq!(c.font_scale, 1.5);
        assert_eq!(c.offsets.subuh, 60);
        assert_eq!(c.subuh_angle, -30.0);
        assert_eq!(c.notify_before_minutes, 1);
        assert_eq!(c.bg_color, "#0f172a");
        assert_eq!(c.manual_location.lat, 90.0);
        c.popup_opacity = 9.0;
        c.hijri_offset_days = 99;
        c.widget_x = Some(50_000);
        c.widget_y = Some(-50_000);
        c.sanitize();
        assert_eq!(c.popup_opacity, 1.0);
        assert_eq!(c.hijri_offset_days, 2);
        assert_eq!(c.widget_x, Some(20_000));
        assert_eq!(c.widget_y, Some(-20_000));
    }

    #[test]
    fn hex_normalization() {
        assert_eq!(normalize_hex("#ABC").as_deref(), Some("#aabbcc"));
        assert_eq!(normalize_hex(" #38BDF8 ").as_deref(), Some("#38bdf8"));
        assert_eq!(normalize_hex("#12345"), None);
        assert_eq!(normalize_hex("38bdf8"), None);
        assert_eq!(normalize_hex("#gggggg"), None);
    }

    #[test]
    fn enum_index_roundtrip() {
        for i in 0..2 {
            assert_eq!(AsharMethod::from_index(i).index(), i);
            assert_eq!(LocationMode::from_index(i).index(), i);
            assert_eq!(TimeSeparator::from_index(i).index(), i);
        }
        for i in 0..7 {
            assert_eq!(WidgetPosition::from_index(i).index(), i);
        }
    }

    #[test]
    fn time_format_separator() {
        assert_eq!(format_hhmm_sep(17.6667, TimeSeparator::Dot), "17.40");
        assert_eq!(format_hhmm_sep(17.6667, TimeSeparator::Colon), "17:40");
        assert_eq!(format_hhmm_sep(24.0, TimeSeparator::Dot), "00.00");
        assert_eq!(format_hhmm_sep(4.4667, TimeSeparator::Dot), "04.28");
    }

    #[test]
    fn reset_kemenag_keeps_appearance() {
        let mut c = Config::default();
        c.ashar_method = AsharMethod::Hanafi;
        c.offsets.subuh = 5;
        c.subuh_angle = -19.0;
        c.location_mode = LocationMode::Manual;
        c.opacity = 0.3;
        c.accent_color = "#ff0000".to_string();
        c.reset_kemenag_defaults();
        assert_eq!(c.ashar_method, AsharMethod::Syafii);
        assert_eq!(c.offsets.subuh, 0);
        assert_eq!(c.subuh_angle, -20.0);
        assert_eq!(c.location_mode, LocationMode::Auto);
        assert_eq!(c.opacity, 0.3);
        assert_eq!(c.accent_color, "#ff0000");
    }

    #[test]
    fn serde_roundtrip() {
        let c = Config::default();
        let json = serde_json::to_string(&c).unwrap();
        let back: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(back.bg_color, c.bg_color);
        assert_eq!(back.ashar_method, c.ashar_method);
        assert_eq!(back.position, c.position);
    }
}
