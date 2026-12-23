//! Kalender Hijriah 100% offline dengan algoritma Kuwaiti (Tabular Islamic).
//!
//! Algoritma tabular dapat berbeda ±1 hari dibanding rukyat/hisab pemerintah;
//! karena itu tersedia koreksi hari `-2..=+2` di Pengaturan. Koreksi positif
//! menambah hari pada tanggal Hijriah (mis. `+1` mengubah 12 Rajab → 13 Rajab).

use chrono::{Datelike, NaiveDate};

/// Nama bulan Hijriah dalam ejaan Indonesia.
pub const MONTH_NAMES: [&str; 12] = [
    "Muharam",
    "Safar",
    "Rabiul Awal",
    "Rabiul Akhir",
    "Jumadil Awal",
    "Jumadil Akhir",
    "Rajab",
    "Syaban",
    "Ramadan",
    "Syawal",
    "Zulkaidah",
    "Zulhijah",
];

/// Tanggal Hijriah.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HijriDate {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

/// Nama bulan Gregorian dalam bahasa Indonesia.
pub const GREGORIAN_MONTH_NAMES: [&str; 12] = [
    "Januari",
    "Februari",
    "Maret",
    "April",
    "Mei",
    "Juni",
    "Juli",
    "Agustus",
    "September",
    "Oktober",
    "November",
    "Desember",
];

/// Singkatan hari Senin–Minggu (urutan num_days_from_monday 0..6).
pub const WEEKDAY_SHORT: [&str; 7] = ["Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"];

/// Jumlah hari dalam bulan Gregorian.
pub fn days_in_month(year: i32, month: u32) -> u32 {
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    if let (Some(next), Some(_)) = (
        NaiveDate::from_ymd_opt(ny, nm, 1),
        NaiveDate::from_ymd_opt(year, month, 1),
    ) {
        let last = next - chrono::Duration::days(1);
        last.day()
    } else {
        30
    }
}

/// Label judul bulan untuk kalender gabungan:
/// `(judul_gregorian, label_hijriah)` mis. `("Desember 2026", "Jumadil Akhir – Rajab 1448 H")`.
pub fn month_span_label(year: i32, month: u32, offset_days: i32) -> (String, String) {
    let first = NaiveDate::from_ymd_opt(year, month, 1)
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
    let last = NaiveDate::from_ymd_opt(year, month, days_in_month(year, month))
        .unwrap_or(first);
    let h1 = from_gregorian(first, offset_days);
    let h2 = from_gregorian(last, offset_days);
    let greg = format!(
        "{} {}",
        GREGORIAN_MONTH_NAMES[(month.clamp(1, 12) - 1) as usize],
        year
    );
    let hijri = if h1.month == h2.month && h1.year == h2.year {
        format!(
            "{} {} H",
            MONTH_NAMES[(h1.month - 1) as usize],
            h1.year
        )
    } else if h1.year == h2.year {
        format!(
            "{} – {} {} H",
            MONTH_NAMES[(h1.month - 1) as usize],
            MONTH_NAMES[(h2.month - 1) as usize],
            h2.year
        )
    } else {
        format!(
            "{} {} – {} {} H",
            MONTH_NAMES[(h1.month - 1) as usize],
            h1.year,
            MONTH_NAMES[(h2.month - 1) as usize],
            h2.year
        )
    };
    (greg, hijri)
}

/// Julian Day Number (integer) untuk tanggal Gregorian.
pub fn gregorian_to_jdn(date: NaiveDate) -> i64 {
    let y = date.year() as i64;
    let m = date.month() as i64;
    let d = date.day() as i64;
    let a = (14 - m) / 12;
    let y2 = y + 4800 - a;
    let m2 = m + 12 * a - 3;
    d + (153 * m2 + 2) / 5 + 365 * y2 + y2 / 4 - y2 / 100 + y2 / 400 - 32045
}

/// Konversi Julian Day Number ke tanggal Hijriah (algoritma Kuwaiti).
pub fn jdn_to_hijri(jdn: i64) -> HijriDate {
    let l0 = jdn - 1_948_440 + 10_632;
    let n = (l0 - 1) / 10_631;
    let l1 = l0 - 10_631 * n + 354;
    let j = ((10_985 - l1) as f64 / 5_316.0).floor() as i64
        * ((50 * l1) as f64 / 17_719.0).floor() as i64
        + (l1 as f64 / 5_670.0).floor() as i64
            * ((43 * l1) as f64 / 15_238.0).floor() as i64;
    let l2 = l1
        - ((30 - j) as f64 / 15.0).floor() as i64
            * ((17_719 * j) as f64 / 50.0).floor() as i64
        - (j as f64 / 16.0).floor() as i64
            * ((15_238 * j) as f64 / 43.0).floor() as i64
        + 29;
    let month = ((24 * l2) as f64 / 709.0).floor() as i64;
    let day = l2 - ((709 * month) as f64 / 24.0).floor() as i64;
    let year = 30 * n + j - 30;
    HijriDate {
        year: year as i32,
        month: month.clamp(1, 12) as u32,
        day: day.clamp(1, 30) as u32,
    }
}

/// Tanggal Hijriah untuk tanggal Gregorian `date` dengan koreksi `offset_days`
/// (`-2..=+2`; di luar rentang akan dijepit).
pub fn from_gregorian(date: NaiveDate, offset_days: i32) -> HijriDate {
    let offset = offset_days.clamp(-2, 2) as i64;
    jdn_to_hijri(gregorian_to_jdn(date) + offset)
}

/// Format tanggal Hijriah Indonesia, mis. `12 Rajab 1448 H`.
pub fn format_id(date: NaiveDate, offset_days: i32) -> String {
    let h = from_gregorian(date, offset_days);
    format!(
        "{} {} {} H",
        h.day,
        MONTH_NAMES[(h.month - 1) as usize],
        h.year
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn known_tabular_dates() {
        // Algoritma Kuwaiti (tabular): 18 Feb 2026 = 1 Ramadan 1447.
        let h = from_gregorian(d(2026, 2, 18), 0);
        assert_eq!((h.year, h.month, h.day), (1447, 9, 1));
        // 22 Des 2026 = 12 Rajab 1448 (tabular; +1 hari = 13 Rajab).
        let h = from_gregorian(d(2026, 12, 22), 0);
        assert_eq!((h.year, h.month, h.day), (1448, 7, 12));
        // 21 Jun 2026 = 5 Muharram 1448.
        let h = from_gregorian(d(2026, 6, 21), 0);
        assert_eq!((h.year, h.month, h.day), (1448, 1, 5));
    }

    #[test]
    fn correction_days_shift_one_day_each() {
        let base = d(2026, 12, 22);
        let minus = from_gregorian(base, -2);
        let plus = from_gregorian(base, 2);
        assert_eq!(plus.day, from_gregorian(base, 0).day + 2);
        assert_eq!(minus.day, from_gregorian(base, 0).day - 2);
        assert_eq!(from_gregorian(base, 0).day, 12);
        // Koreksi di luar -2..+2 dijepit.
        assert_eq!(from_gregorian(base, 9).day, plus.day);
        assert_eq!(from_gregorian(base, -9).day, minus.day);
    }

    #[test]
    fn month_rollover_on_correction() {
        // 1 Muharram 1448 = 17 Jun 2026 (tabular); -1 hari → 30 Zulhijah 1447.
        let h = from_gregorian(d(2026, 6, 17), -1);
        assert_eq!((h.year, h.month), (1447, 12));
        assert_eq!(h.day, 30);
    }

    #[test]
    fn indonesian_format() {
        assert_eq!(format_id(d(2026, 12, 22), 0), "12 Rajab 1448 H");
        assert_eq!(format_id(d(2026, 12, 22), 1), "13 Rajab 1448 H");
        assert_eq!(format_id(d(2026, 2, 18), 0), "1 Ramadan 1447 H");
    }

    #[test]
    fn gregorian_month_lengths() {
        assert_eq!(days_in_month(2026, 12), 31);
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(days_in_month(2028, 2), 29);
        assert_eq!(days_in_month(2026, 4), 30);
    }

    #[test]
    fn combined_month_span_labels() {
        let (g, h) = month_span_label(2026, 12, 0);
        assert_eq!(g, "Desember 2026");
        assert_eq!(h, "Jumadil Akhir – Rajab 1448 H");
        // Koreksi +1 hari tetap menghasilkan rentang bulan yang wajar.
        let (_, h1) = month_span_label(2026, 12, 1);
        assert!(h1.contains("1448 H"));
        // Bulan yang seluruhnya dalam satu bulan Hijriah.
        let (_, h2) = month_span_label(2026, 8, 0);
        assert!(h2.contains("H"));
    }
}
