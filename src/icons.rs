//! Ikon SVG berwarna cerah untuk setiap waktu sholat.
//!
//! Aset SVG lokal di `assets/icons/` sudah berwarna penuh (gradien hangat:
//! keemasan, jingga, senja, dan malam) agar serasi dengan ikon colorful di
//! dash/taskbar. Dirender menjadi `gdk::Texture` 64×64 sehingga tetap tajam di
//! berbagai skala dan tidak bergantung font emoji.

use gtk4 as gtk;
use gtk::gdk;
use gtk::glib;

/// Nama kunci ikon sesuai urutan baris (Imsak s.d. Isya).
#[cfg_attr(not(test), allow(dead_code))]
pub const ICON_KEYS: [&str; 8] = [
    "imsak", "subuh", "terbit", "syuruq", "dzuhur", "ashar", "maghrib", "isya",
];

/// Template SVG untuk kunci ikon tertentu.
pub fn svg_template(key: &str) -> &'static str {
    match key {
        "imsak" => include_str!("../assets/icons/imsak.svg"),
        "subuh" => include_str!("../assets/icons/subuh.svg"),
        "terbit" => include_str!("../assets/icons/terbit.svg"),
        "syuruq" => include_str!("../assets/icons/syuruq.svg"),
        "dzuhur" => include_str!("../assets/icons/dzuhur.svg"),
        "ashar" => include_str!("../assets/icons/ashar.svg"),
        "maghrib" => include_str!("../assets/icons/maghrib.svg"),
        "isya" => include_str!("../assets/icons/isya.svg"),
        _ => include_str!("../assets/icons/dzuhur.svg"),
    }
}

/// Petakan nama baris ("Imsak", "Subuh", …) ke kunci ikon.
pub fn key_for_name(name: &str) -> &'static str {
    match name {
        "Imsak" => "imsak",
        "Subuh" => "subuh",
        "Terbit" => "terbit",
        "Syuruq" => "syuruq",
        "Dzuhur" => "dzuhur",
        "Ashar" => "ashar",
        "Maghrib" => "maghrib",
        "Isya" => "isya",
        _ => "dzuhur",
    }
}

/// Render ikon SVG 64×64 menjadi tekstur GDK.
///
/// `_color_hex` dipertahankan agar tanda panggil lama tetap kompatibel; ikon
/// kini berwarna penuh dari gradien SVG-nya sendiri.
pub fn texture(key: &str, _color_hex: &str) -> Option<gdk::Texture> {
    let data = svg_template(key);
    let bytes = glib::Bytes::from_owned(data.as_bytes().to_vec());
    gdk::Texture::from_bytes(&bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_templates_are_colorful_svg() {
        for key in ICON_KEYS {
            let svg = svg_template(key);
            assert!(svg.contains("<svg"), "{key} bukan svg");
            assert!(svg.contains("linearGradient") || svg.contains("radialGradient"), "{key} tanpa gradien warna");
            assert!(!svg.contains("currentColor"), "{key} masih symbolic/dualtone");
            assert!(svg.contains("viewBox=\"0 0 24 24\""), "{key} viewBox salah");
        }
    }

    #[test]
    fn name_mapping() {
        assert_eq!(key_for_name("Imsak"), "imsak");
        assert_eq!(key_for_name("Subuh"), "subuh");
        assert_eq!(key_for_name("Maghrib"), "maghrib");
        assert_eq!(key_for_name("Isya"), "isya");
        assert_eq!(key_for_name("Tidak Ada"), "dzuhur");
    }
}
