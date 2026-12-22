//! Tema dinamis: mengubah konfigurasi tampilan menjadi CSS dan warna ikon.
//!
//! `style.css` berisi token `@NAMA@` yang diganti di sini setiap kali pengguna
//! mengubah warna / opacity / radius / padding / skala font di Pengaturan.

use crate::config::Config;
use gtk4 as gtk;
use gtk::gdk;

/// CSS mentah dengan token `@NAMA@`.
const STYLE_TEMPLATE: &str = include_str!("../style.css");

/// Uraian warna hex `#rrggbb` menjadi (r, g, b) 0–255.
pub fn parse_hex(hex: &str) -> (u8, u8, u8) {
    let s = hex.trim().trim_start_matches('#');
    if s.len() == 3 {
        let r = u8::from_str_radix(&s[0..1].repeat(2), 16).unwrap_or(0);
        let g = u8::from_str_radix(&s[1..2].repeat(2), 16).unwrap_or(0);
        let b = u8::from_str_radix(&s[2..3].repeat(2), 16).unwrap_or(0);
        return (r, g, b);
    }
    if s.len() != 6 {
        return (15, 23, 42);
    }
    (
        u8::from_str_radix(&s[0..2], 16).unwrap_or(15),
        u8::from_str_radix(&s[2..4], 16).unwrap_or(23),
        u8::from_str_radix(&s[4..6], 16).unwrap_or(42),
    )
}

/// Format warna hex menjadi `#rrggbb`.
pub fn to_hex(r: u8, g: u8, b: u8) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Warna hex dengan alpha → `rgba(r, g, b, a)` untuk CSS.
pub fn rgba(hex: &str, alpha: f64) -> String {
    let (r, g, b) = parse_hex(hex);
    format!("rgba({r}, {g}, {b}, {:.3})", alpha.clamp(0.0, 1.0))
}

/// Campur `fg` di atas `bg` dengan bobot `t` (0 = bg, 1 = fg) → hex.
pub fn blend_hex(fg: &str, bg: &str, t: f64) -> String {
    let (fr, fg_, fb) = parse_hex(fg);
    let (br, bg_, bb) = parse_hex(bg);
    let t = t.clamp(0.0, 1.0);
    let mix = |a: u8, b: u8| (a as f64 * t + b as f64 * (1.0 - t)).round() as u8;
    to_hex(mix(fr, br), mix(fg_, bg_), mix(fb, bb))
}

/// Konversi `#rrggbb` (+ alpha) menjadi `gdk::RGBA` (komponen 0.0–1.0).
pub fn gdk_rgba(hex: &str, alpha: f64) -> gdk::RGBA {
    let (r, g, b) = parse_hex(hex);
    gdk::RGBA::new(
        r as f32 / 255.0,
        g as f32 / 255.0,
        b as f32 / 255.0,
        alpha.clamp(0.0, 1.0) as f32,
    )
}

/// Konversi `gdk::RGBA` menjadi `#rrggbb` huruf kecil.
pub fn hex_from_gdk(c: &gdk::RGBA) -> String {
    let ch = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    to_hex(ch(c.red()), ch(c.green()), ch(c.blue()))
}

/// Warna ikon baris biasa: campuran warna teks dengan latar (lebih lembut).
pub fn icon_normal(cfg: &Config) -> String {
    blend_hex(&cfg.text_color, &cfg.bg_color, 0.55)
}

/// Susun CSS final dari template + token tampilan pengguna.
pub fn css(cfg: &Config) -> String {
    let bg = rgba(&cfg.bg_color, cfg.opacity);
    let text = cfg.text_color.clone();
    let accent = cfg.accent_color.clone();

    let border = rgba(&text, 0.16);
    let border_top = rgba(&text, 0.26);
    let text_muted = blend_hex(&text, &cfg.bg_color, 0.66);
    let text_soft = blend_hex(&text, &cfg.bg_color, 0.86);

    let accent_soft = rgba(&accent, 0.15);
    let accent_border = rgba(&accent, 0.38);
    let accent_bg = rgba(&accent, 0.17);
    let accent_border_strong = rgba(&accent, 0.58);

    let radius = cfg.border_radius;
    let radius_inner = (radius - 4.0).max(4.0);
    let radius_small = (radius * 0.55).max(4.0);

    let pad = cfg.padding;
    let cd_pad_v = (pad * 0.70).max(4.0);
    let cd_pad_h = (pad * 0.85).max(6.0);
    let row_pad_v = (pad * 0.33).max(3.0);
    let row_pad_h = (pad * 0.50).max(4.0);

    let fs = cfg.font_scale;
    let fs_title = 10.5 * fs;
    let fs_loc = 11.5 * fs;
    let fs_cd_title = 12.5 * fs;
    let fs_cd_time = 25.0 * fs;
    let fs_row = 13.5 * fs;

    let replacements: [(&str, String); 22] = [
        ("@BG@", bg),
        ("@BORDER@", border),
        ("@BORDER_TOP@", border_top),
        ("@RADIUS_INNER@", format!("{radius_inner:.1}")),
        ("@RADIUS_SMALL@", format!("{radius_small:.1}")),
        ("@RADIUS@", format!("{radius:.1}")),
        ("@PAD@", format!("{pad:.1}")),
        ("@CD_PAD_V@", format!("{cd_pad_v:.1}")),
        ("@CD_PAD_H@", format!("{cd_pad_h:.1}")),
        ("@ROW_PAD_V@", format!("{row_pad_v:.1}")),
        ("@ROW_PAD_H@", format!("{row_pad_h:.1}")),
        ("@TEXT_MUTED@", text_muted),
        ("@TEXT_SOFT@", text_soft),
        ("@TEXT@", text),
        ("@ACCENT_SOFT@", accent_soft),
        ("@ACCENT_BORDER_STRONG@", accent_border_strong),
        ("@ACCENT_BORDER@", accent_border),
        ("@ACCENT_BG@", accent_bg),
        ("@ACCENT@", accent),
        ("@FS_TITLE@", format!("{fs_title:.1}")),
        ("@FS_LOC@", format!("{fs_loc:.1}")),
        ("@FS_CD_TITLE@", format!("{fs_cd_title:.1}")),
    ];
    let mut out = STYLE_TEMPLATE.to_string();
    // Token yang lebih panjang diganti lebih dulu agar tidak saling menimpa.
    let mut extra: Vec<(&str, String)> = vec![
        ("@FS_CD_TIME@", format!("{fs_cd_time:.1}")),
        ("@FS_ROW@", format!("{fs_row:.1}")),
    ];
    extra.extend(replacements);
    for (token, value) in extra {
        out = out.replace(token, &value);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_parsing_and_blending() {
        assert_eq!(parse_hex("#ff8000"), (255, 128, 0));
        assert_eq!(parse_hex("#abc"), (170, 187, 204));
        assert_eq!(blend_hex("#ffffff", "#000000", 0.5), "#808080");
        assert_eq!(blend_hex("#000000", "#ffffff", 0.0), "#ffffff");
        assert_eq!(to_hex(56, 189, 248), "#38bdf8");
    }

    #[test]
    fn rgba_format() {
        assert_eq!(rgba("#38bdf8", 0.15), "rgba(56, 189, 248, 0.150)");
    }

    #[test]
    fn css_has_no_leftover_tokens() {
        let css = css(&Config::default());
        assert!(!css.contains('@'), "masih ada token tersisa");
        assert!(css.contains("rgba(15, 23, 42, 0.840)"));
        assert!(css.contains("#38bdf8"));
        assert!(css.contains("font-size: 13.5px"));
    }

    #[test]
    fn css_reflects_theme_changes() {
        let mut cfg = Config::default();
        cfg.opacity = 0.5;
        cfg.border_radius = 20.0;
        cfg.font_scale = 1.2;
        cfg.accent_color = "#ff0000".to_string();
        let css = css(&cfg);
        assert!(css.contains("rgba(15, 23, 42, 0.500)"));
        assert!(css.contains("border-radius: 20.0px"));
        assert!(css.contains("font-size: 16.2px"));
        assert!(css.contains("rgba(255, 0, 0, 0.170)"));
    }
}
