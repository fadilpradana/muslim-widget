//! Deteksi lokasi otomatis via ip-api.com dengan cache 1 jam dan fallback offline.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use crate::paths;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Lama cache berlaku (detik).
const CACHE_TTL_SECS: u64 = 3600;
/// Timeout request HTTP ke ip-api.com (detik).
const FETCH_TIMEOUT_SECS: u64 = 6;

/// Fallback jika offline dan cache kosong: Baturaja Timur, OKU, Sumatera Selatan.
const FALLBACK_LAT: f64 = -4.12;
const FALLBACK_LON: f64 = 104.17;
const FALLBACK_ELEV_M: f64 = 50.0;
const FALLBACK_LABEL: &str = "Baturaja Timur (Default)";

/// Elevasi default untuk lokasi hasil deteksi (ip-api tidak menyediakan elevasi).
const DEFAULT_ELEV_M: f64 = 50.0;

const API_URL: &str =
    "http://ip-api.com/json/?fields=status,city,regionName,countryCode,lat,lon,timezone";

/// Data lokasi yang dipakai untuk perhitungan jadwal sholat.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Location {
    pub lat: f64,
    pub lon: f64,
    pub elevation_m: f64,
    pub city: String,
    pub region: String,
    /// Label siap tampil, mis. "Palembang, Sumatera Selatan".
    pub label: String,
}

impl Location {
    /// Lokasi cadangan ketika offline dan cache belum tersedia.
    pub fn fallback() -> Self {
        Location {
            lat: FALLBACK_LAT,
            lon: FALLBACK_LON,
            elevation_m: FALLBACK_ELEV_M,
            city: "Baturaja Timur".to_string(),
            region: "Sumatera Selatan".to_string(),
            label: FALLBACK_LABEL.to_string(),
        }
    }

    /// Lokasi manual dari Pengaturan (nama bebas, lintang, bujur, elevasi).
    pub fn manual(name: &str, lat: f64, lon: f64, elevation_m: f64) -> Self {
        let trimmed = name.trim();
        let (city, label) = if trimmed.is_empty() {
            (
                "Lokasi Manual".to_string(),
                format!("{lat:.3}°, {lon:.3}°"),
            )
        } else {
            (trimmed.to_string(), trimmed.to_string())
        };
        Location {
            lat,
            lon,
            elevation_m,
            city,
            region: String::new(),
            label,
        }
    }

    /// Offset zona waktu dari sistem (`chrono::Local`) dalam jam, mis. WIB = 7.0.
    pub fn timezone_offset_hours() -> f64 {
        chrono::Local::now().offset().local_minus_utc() as f64 / 3600.0
    }
}

/// Lokasi dari cache (walau sudah kedaluwarsa) atau fallback offline, tanpa
/// melakukan request jaringan. Dipakai untuk tampilan awal yang instan.
pub fn cached_or_fallback() -> Location {
    read_cache()
        .map(|c| c.location)
        .unwrap_or_else(Location::fallback)
}

/// Bentuk respons ip-api.com yang dipakai.
#[derive(Debug, Deserialize)]
struct IpApiResponse {
    #[serde(default)]
    status: String,
    #[serde(default)]
    city: Option<String>,
    #[serde(rename = "regionName", default)]
    region_name: Option<String>,
    #[serde(default)]
    lat: Option<f64>,
    #[serde(default)]
    lon: Option<f64>,
}

/// Isi file cache `~/.cache/muslim_widget_loc.json`.
#[derive(Debug, Serialize, Deserialize)]
struct CacheEntry {
    fetched_at: u64,
    location: Location,
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// `~/.cache/muslim_widget_loc.json`
fn cache_path() -> PathBuf {
    paths::cache_file("muslim_widget_loc.json")
}

fn read_cache() -> Option<CacheEntry> {
    let raw = fs::read_to_string(cache_path()).ok()?;
    let entry: CacheEntry = serde_json::from_str(&raw).ok()?;
    // Validasi dasar supaya cache korup tidak menghasilkan jadwal ngawur.
    if !entry.location.lat.is_finite()
        || !entry.location.lon.is_finite()
        || entry.location.lat.abs() > 90.0
        || entry.location.lon.abs() > 180.0
    {
        return None;
    }
    Some(entry)
}

fn write_cache(location: &Location) {
    let path = cache_path();
    let Some(parent) = path.parent() else {
        return;
    };
    if fs::create_dir_all(parent).is_err() {
        return;
    }
    let entry = CacheEntry {
        fetched_at: now_unix_secs(),
        location: location.clone(),
    };
    if let Ok(json) = serde_json::to_string_pretty(&entry) {
        // Tulis atomik: file sementara lalu rename.
        let tmp = path.with_extension("json.tmp");
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, &path);
        }
    }
}

/// Terjemahkan nama region ip-api (bahasa Inggris) ke nama provinsi Indonesia.
fn localize_region(region: &str) -> &str {
    match region.trim() {
        "Aceh" | "Nanggroe Aceh Darussalam" => "Aceh",
        "North Sumatra" => "Sumatera Utara",
        "West Sumatra" => "Sumatera Barat",
        "Riau" => "Riau",
        "Jambi" => "Jambi",
        "South Sumatra" => "Sumatera Selatan",
        "Bengkulu" => "Bengkulu",
        "Lampung" => "Lampung",
        "Bangka Belitung Islands" => "Kepulauan Bangka Belitung",
        "Riau Islands" => "Kepulauan Riau",
        "Banten" => "Banten",
        "Jakarta" | "Daerah Khusus Ibukota Jakarta" => "DKI Jakarta",
        "West Java" => "Jawa Barat",
        "Central Java" => "Jawa Tengah",
        "Yogyakarta" | "DI Yogyakarta" | "Daerah Istimewa Yogyakarta" => "DI Yogyakarta",
        "East Java" => "Jawa Timur",
        "Bali" => "Bali",
        "West Nusa Tenggara" => "Nusa Tenggara Barat",
        "East Nusa Tenggara" => "Nusa Tenggara Timur",
        "West Kalimantan" => "Kalimantan Barat",
        "Central Kalimantan" => "Kalimantan Tengah",
        "South Kalimantan" => "Kalimantan Selatan",
        "East Kalimantan" => "Kalimantan Timur",
        "North Kalimantan" => "Kalimantan Utara",
        "North Sulawesi" => "Sulawesi Utara",
        "Gorontalo" => "Gorontalo",
        "Central Sulawesi" => "Sulawesi Tengah",
        "West Sulawesi" => "Sulawesi Barat",
        "South Sulawesi" => "Sulawesi Selatan",
        "Southeast Sulawesi" => "Sulawesi Tenggara",
        "Maluku" => "Maluku",
        "North Maluku" => "Maluku Utara",
        "West Papua" | "Papua Barat" => "Papua Barat",
        "Papua" => "Papua",
        other => other,
    }
}

/// Ambil lokasi dari ip-api.com dengan batas waktu 6 detik.
fn fetch_from_api() -> Option<Location> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(FETCH_TIMEOUT_SECS))
        .user_agent("sholat-widget/0.1 (+gtk4)")
        .build();

    let response = agent.get(API_URL).call().ok()?;
    let data: IpApiResponse = response.into_json().ok()?;

    if data.status != "success" {
        return None;
    }
    let lat = data.lat?;
    let lon = data.lon?;
    if !lat.is_finite() || !lon.is_finite() || lat.abs() > 90.0 || lon.abs() > 180.0 {
        return None;
    }

    let city = data.city.unwrap_or_default().trim().to_string();
    let raw_region = data.region_name.unwrap_or_default().trim().to_string();
    let region = localize_region(&raw_region).to_string();

    let label = match (city.is_empty(), region.is_empty()) {
        (false, false) => format!("{city}, {region}"),
        (false, true) => city.clone(),
        (true, false) => region.clone(),
        (true, true) => format!("{lat:.3}°, {lon:.3}°"),
    };

    Some(Location {
        lat,
        lon,
        elevation_m: DEFAULT_ELEV_M,
        city,
        region,
        label,
    })
}

/// Ambil lokasi terkini.
///
/// - `force_refresh = false`: pakai cache bila umurnya < 1 jam; jika kedaluwarsa
///   coba fetch, lalu pakai cache lama bila offline, atau fallback bila kosong.
/// - `force_refresh = true`: selalu coba fetch (tetap fallback ke cache/fallback
///   bila gagal), sehingga tombol refresh tidak pernah membuat widget kosong.
///
/// Fungsi ini memblokir (hingga ±6 detik), panggil dari thread terpisah.
pub fn get_location(force_refresh: bool) -> Location {
    let cache = read_cache();

    if !force_refresh {
        if let Some(entry) = &cache {
            if now_unix_secs().saturating_sub(entry.fetched_at) < CACHE_TTL_SECS {
                return entry.location.clone();
            }
        }
    }

    match fetch_from_api() {
        Some(loc) => {
            write_cache(&loc);
            loc
        }
        // Offline / gagal: cache lama (jika ada) lebih baik daripada fallback.
        None => cache.map(|c| c.location).unwrap_or_else(Location::fallback),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_values_match_spec() {
        let f = Location::fallback();
        assert!((f.lat - (-4.12)).abs() < 1e-12);
        assert!((f.lon - 104.17).abs() < 1e-12);
        assert!((f.elevation_m - 50.0).abs() < 1e-12);
        assert_eq!(f.label, "Baturaja Timur (Default)");
    }

    #[test]
    fn region_localization() {
        assert_eq!(localize_region("South Sumatra"), "Sumatera Selatan");
        assert_eq!(localize_region("West Java"), "Jawa Barat");
        assert_eq!(localize_region("Daerah Khusus Ibukota Jakarta"), "DKI Jakarta");
        assert_eq!(localize_region("Unknown Region"), "Unknown Region");
    }

    #[test]
    fn cache_path_is_in_home_cache() {
        let p = cache_path();
        assert_eq!(p.file_name().and_then(|s| s.to_str()), Some("muslim_widget_loc.json"), "path = {}", p.display());
        #[cfg(target_os = "linux")]
        assert!(p.ends_with(".cache/muslim_widget_loc.json"), "path = {}", p.display());
    }
}
