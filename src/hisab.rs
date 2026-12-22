//! Perhitungan jadwal sholat metode Kemenag RI — 100% offline.
//!
//! Alur perhitungan:
//! 1. Julian Day (JD) dari tanggal lokal + zona waktu sistem.
//! 2. Posisi matahari (deklinasi & equation of time) dengan algoritma
//!    Jean Meeus (low accuracy, akurasi < 0.01° untuk deklinasi).
//! 3. Transit meridian (zawal) = 12 + TZ - lon/15 - EoT/60.
//! 4. Sudut jam (hour angle) untuk tiap ketinggian matahari.
//! 5. Koreksi elevasi (dip) `0.0347 * sqrt(elev_m)` + refraksi `0.833°`
//!    untuk Terbit & Maghrib, ihtiyat 2 menit, dan Ashar (Syafi'i/Hanafi).
//!
//! Default tetap Kemenag RI: Subuh -20°, Isya -18°, Ashar Syafi'i, ihtiyat 2
//! menit, Imsak 10 menit sebelum Subuh. Syuruq (matahari terbit penuh) dihitung
//! 15 menit setelah Terbit. Opsi `HisabOptions` hanya menambah koreksi opsional
//! di atas hasil default tersebut.

use crate::config::AsharMethod;
use chrono::{Datelike, NaiveDate};

/// Ihtiyat standar Kemenag RI dalam menit.
pub const IHTIYAT_MINUTES: f64 = 2.0;
/// Selisih Imsak terhadap Subuh (menit).
pub const IMSAK_BEFORE_SUBUH_MINUTES: f64 = 10.0;
/// Selisih Syuruq terhadap Terbit (menit): saat piringan matahari sudah terbit
/// penuh / naik sekitar satu tombak, dipakai sebagai batas akhir waktu Subuh.
pub const SYURUQ_AFTER_TERBIT_MINUTES: f64 = 15.0;

/// Sudut Subuh default Kemenag RI (derajat, negatif = di bawah ufuk).
pub const DEFAULT_SUBUH_ANGLE: f64 = -20.0;
/// Sudut Isya default Kemenag RI (derajat, negatif = di bawah ufuk).
pub const DEFAULT_ISYA_ANGLE: f64 = -18.0;

/// Ketinggian matahari saat terbit/terbenam: refraksi 0.833° (setengah
/// diameter + refraksi atmosfer) ditambah sudut dip akibat elevasi.
const HORIZON_REFRACTION_DEG: f64 = 0.833;

/// Opsi koreksi tambahan (semua default = Kemenag RI murni).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HisabOptions {
    pub ashar_method: AsharMethod,
    /// Sudut Subuh dalam derajat (default -20.0).
    pub subuh_angle: f64,
    /// Sudut Isya dalam derajat (default -18.0).
    pub isya_angle: f64,
    /// Koreksi manual dalam jam untuk
    /// [Imsak, Subuh, Terbit, Syuruq, Dzuhur, Ashar, Maghrib, Isya].
    pub offsets_hours: [f64; 8],
}

impl Default for HisabOptions {
    fn default() -> Self {
        HisabOptions {
            ashar_method: AsharMethod::Syafii,
            subuh_angle: DEFAULT_SUBUH_ANGLE,
            isya_angle: DEFAULT_ISYA_ANGLE,
            offsets_hours: [0.0; 8],
        }
    }
}

/// Hasil perhitungan jadwal sholat untuk satu hari (dalam jam lokal, desimal).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrayerTimes {
    pub imsak: f64,
    pub subuh: f64,
    pub terbit: f64,
    pub syuruq: f64,
    pub dzuhur: f64,
    pub ashar: f64,
    pub maghrib: f64,
    pub isya: f64,
}

/// Sholat wajib berikutnya.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NextPrayer {
    /// Nama sholat: "Subuh" | "Dzuhur" | "Ashar" | "Maghrib" | "Isya".
    pub name: &'static str,
    /// Waktu sholat dalam jam lokal desimal (bisa > 24 jika Subuh besok).
    pub time_hours: f64,
    /// Sisa waktu dalam detik.
    pub remaining_secs: i64,
}

fn deg2rad(d: f64) -> f64 {
    d.to_radians()
}

fn rad2deg(r: f64) -> f64 {
    r.to_degrees()
}

/// Julian Day untuk tanggal Gregorian `year-month-day` pada pukul `hour_utc`
/// UTC (desimal, 0.0–24.0). Algoritma Meeus bab 7.
pub fn julian_day(year: i32, month: u32, day: u32, hour_utc: f64) -> f64 {
    let (y, m) = if month <= 2 {
        (year - 1, month as i32 + 12)
    } else {
        (year, month as i32)
    };
    let a = (y as f64 / 100.0).floor();
    let b = 2.0 - a + (a / 4.0).floor();
    (365.25 * (y as f64 + 4716.0)).floor()
        + (30.6001 * (m as f64 + 1.0)).floor()
        + day as f64
        + b
        - 1524.5
        + hour_utc / 24.0
}

/// Posisi matahari: deklinasi (radian) dan equation of time (menit).
struct SunPosition {
    /// Deklinasi matahari dalam radian.
    dec_rad: f64,
    /// Equation of time dalam menit (waktu matahari sejati − waktu rata-rata).
    eot_min: f64,
}

/// Deklinasi & equation of time dari Julian Day (Meeus bab 28, low accuracy).
fn sun_position(jd: f64) -> SunPosition {
    let t = (jd - 2_451_545.0) / 36_525.0;

    // Longitude rata-rata & anomali rata-rata matahari (derajat).
    let l0 = (280.46646 + 36_000.76983 * t + 0.0003032 * t * t).rem_euclid(360.0);
    let m = 357.52911 + 35_999.05029 * t - 0.0001537 * t * t;
    let m_rad = deg2rad(m);

    // Eksentrisitas orbit bumi.
    let e = 0.016708634 - 0.000042037 * t - 0.0000001267 * t * t;

    // Persamaan pusat.
    let c = m_rad.sin() * (1.914602 - 0.004817 * t - 0.000014 * t * t)
        + (2.0 * m_rad).sin() * (0.019993 - 0.000101 * t)
        + (3.0 * m_rad).sin() * 0.000289;

    // Longitude sejati → longitude tampak (koreksi nutasi & aberasi).
    let true_long = l0 + c;
    let omega = 125.04 - 1934.136 * t;
    let lambda = deg2rad(true_long - 0.00569 - 0.00478 * deg2rad(omega).sin());

    // Obliquity of the ecliptic (rata-rata + koreksi nutasi).
    let eps0_arcsec = 46.815 * t + 0.00059 * t * t - 0.001813 * t * t * t;
    let eps0 = 23.0 + (26.0 + 21.448 / 60.0) / 60.0 - eps0_arcsec / 3600.0;
    let eps = deg2rad(eps0 + 0.00256 * deg2rad(omega).cos());

    // Deklinasi matahari: sin(δ) = sin(ε) · sin(λ).
    let dec_rad = (eps.sin() * lambda.sin()).clamp(-1.0, 1.0).asin();

    // Equation of time (rumus Meeus 28.3).
    let y = (eps / 2.0).tan().powi(2);
    let l0_rad = deg2rad(l0);
    let eot_rad = y * (2.0 * l0_rad).sin() - 2.0 * e * m_rad.sin()
        + 4.0 * e * y * m_rad.sin() * (2.0 * l0_rad).cos()
        - 0.5 * y * y * (4.0 * l0_rad).sin()
        - 1.25 * e * e * (2.0 * m_rad).sin();

    SunPosition {
        dec_rad,
        eot_min: 4.0 * rad2deg(eot_rad),
    }
}

/// Sudut jam (derajat) saat pusat matahari berada pada ketinggian `altitude_deg`.
/// Nilai cosinus dijepit ke [-1, 1] agar tetap menghasilkan nilai untuk lintang tinggi.
fn hour_angle_deg(lat_deg: f64, dec_rad: f64, altitude_deg: f64) -> f64 {
    let lat_rad = deg2rad(lat_deg);
    let cos_h = (deg2rad(altitude_deg).sin() - lat_rad.sin() * dec_rad.sin())
        / (lat_rad.cos() * dec_rad.cos());
    rad2deg(cos_h.clamp(-1.0, 1.0).acos())
}

/// Sudut dip ufuk akibat ketinggian tempat (derajat).
pub fn dip_deg(elevation_m: f64) -> f64 {
    0.0347 * elevation_m.max(0.0).sqrt()
}

/// Ketinggian matahari saat Ashar.
///
/// Bayangan = faktor × tinggi benda + bayangan Dzuhur, sehingga
/// `cot(alt) = faktor + tan(|lat − dec|)`, dengan faktor 1 (Syafi'i) atau
/// 2 (Hanafi). Maka `tan(alt) = faktor / (faktor + tan(|lat − dec|))`.
fn ashar_altitude_deg(lat: f64, dec_rad: f64, method: AsharMethod) -> f64 {
    let s = deg2rad((lat - rad2deg(dec_rad)).abs()).tan();
    let factor = match method {
        AsharMethod::Syafii => 1.0,
        AsharMethod::Hanafi => 2.0,
    };
    rad2deg((1.0 / (factor + s)).atan())
}

impl PrayerTimes {
    /// Hitung jadwal sholat default Kemenag RI (tanpa koreksi tambahan).
    pub fn compute(
        date: NaiveDate,
        lat: f64,
        lon: f64,
        elevation_m: f64,
        tz_hours: f64,
    ) -> PrayerTimes {
        PrayerTimes::compute_with(
            date,
            lat,
            lon,
            elevation_m,
            tz_hours,
            &HisabOptions::default(),
        )
    }

    /// Hitung jadwal sholat untuk `date` di koordinat (`lat`, `lon`) dengan
    /// elevasi `elevation_m` (meter) dan offset zona waktu lokal `tz_hours`
    /// (mis. WIB = 7.0, WITA = 8.0, WIT = 9.0), ditambah opsi koreksi.
    pub fn compute_with(
        date: NaiveDate,
        lat: f64,
        lon: f64,
        elevation_m: f64,
        tz_hours: f64,
        opts: &HisabOptions,
    ) -> PrayerTimes {
        let (year, month, day) = (date.year(), date.month(), date.day());

        // Estimasi awal posisi matahari pada tengah hari lokal (dikonversi ke UT).
        let jd_noon_utc = julian_day(year, month, day, 12.0 - tz_hours);
        let sun0 = sun_position(jd_noon_utc);
        let transit0 = 12.0 + tz_hours - lon / 15.0 - sun0.eot_min / 60.0;

        // Iterasi kedua: evaluasi posisi matahari tepat di sekitar transit meridian.
        let jd_transit_utc = julian_day(year, month, day, transit0 - tz_hours);
        let sun = sun_position(jd_transit_utc);
        let dec_rad = sun.dec_rad;

        // Transit meridian (zawal) dalam jam lokal.
        let transit = 12.0 + tz_hours - lon / 15.0 - sun.eot_min / 60.0;

        // Ihtiyat 2 menit (dalam jam).
        let ihtiyat = IHTIYAT_MINUTES / 60.0;

        // Ketinggian matahari saat terbit/terbenam:
        // -(refraksi 0.833° + dip elevasi).
        let horizon_alt = -(HORIZON_REFRACTION_DEG + dip_deg(elevation_m));

        // Sudut jam untuk masing-masing ketinggian.
        let ha_subuh = hour_angle_deg(lat, dec_rad, opts.subuh_angle) / 15.0;
        let ha_isya = hour_angle_deg(lat, dec_rad, opts.isya_angle) / 15.0;
        let ha_terbit = hour_angle_deg(lat, dec_rad, horizon_alt) / 15.0;

        // Ashar Syafi'i (default) atau Hanafi.
        let ashar_alt = ashar_altitude_deg(lat, dec_rad, opts.ashar_method);
        let ha_ashar = hour_angle_deg(lat, dec_rad, ashar_alt) / 15.0;

        // Subuh & Isya: sudut di bawah ufuk (default -20° / -18°) + ihtiyat 2 menit.
        let subuh_base = transit - ha_subuh + ihtiyat;
        let isya_base = transit + ha_isya + ihtiyat;

        // Imsak: 10 menit sebelum Subuh (dihitung dari Subuh dasar Kemenag).
        let imsak_base = subuh_base - IMSAK_BEFORE_SUBUH_MINUTES / 60.0;

        // Terbit: matahari terbit dikurangi ihtiyat 2 menit (lebih awal).
        let terbit_base = transit - ha_terbit - ihtiyat;

        // Syuruq: matahari sudah terbit penuh (15 menit setelah Terbit).
        let syuruq_base = terbit_base + SYURUQ_AFTER_TERBIT_MINUTES / 60.0;

        // Dzuhur: transit meridian + ihtiyat 2 menit.
        let dzuhur_base = transit + ihtiyat;

        // Ashar: bayangan = tinggi benda + bayangan Dzuhur, + ihtiyat 2 menit.
        let ashar_base = transit + ha_ashar + ihtiyat;

        // Maghrib: matahari terbenam + ihtiyat 2 menit (lebih lambat).
        let maghrib_base = transit + ha_terbit + ihtiyat;

        // Terapkan koreksi menit manual per waktu.
        let o = opts.offsets_hours;

        PrayerTimes {
            imsak: imsak_base + o[0],
            subuh: subuh_base + o[1],
            terbit: terbit_base + o[2],
            syuruq: syuruq_base + o[3],
            dzuhur: dzuhur_base + o[4],
            ashar: ashar_base + o[5],
            maghrib: maghrib_base + o[6],
            isya: isya_base + o[7],
        }
    }

    /// Delapan baris jadwal sesuai urutan tampilan (Imsak s.d. Isya).
    pub fn rows(&self) -> [(&'static str, f64); 8] {
        [
            ("Imsak", self.imsak),
            ("Subuh", self.subuh),
            ("Terbit", self.terbit),
            ("Syuruq", self.syuruq),
            ("Dzuhur", self.dzuhur),
            ("Ashar", self.ashar),
            ("Maghrib", self.maghrib),
            ("Isya", self.isya),
        ]
    }

    /// Lima sholat wajib (untuk penentuan sholat berikutnya).
    pub fn wajib(&self) -> [(&'static str, f64); 5] {
        [
            ("Subuh", self.subuh),
            ("Dzuhur", self.dzuhur),
            ("Ashar", self.ashar),
            ("Maghrib", self.maghrib),
            ("Isya", self.isya),
        ]
    }

    /// Cari sholat wajib berikutnya dari `now_hours` (jam lokal desimal, 0–24).
    /// Jika sekarang sudah melewati Isya, lanjut ke Subuh hari berikutnya.
    pub fn next_prayer(&self, now_hours: f64) -> NextPrayer {
        for (name, t) in self.wajib() {
            if now_hours < t {
                return NextPrayer {
                    name,
                    time_hours: t,
                    remaining_secs: ((t - now_hours) * 3600.0).round().max(0.0) as i64,
                };
            }
        }
        // Setelah Isya → Subuh besok (24 jam kemudian).
        let target = self.subuh + 24.0;
        NextPrayer {
            name: "Subuh",
            time_hours: target,
            remaining_secs: ((target - now_hours) * 3600.0).round().max(0.0) as i64,
        }
    }
}

/// Format jam desimal ke "HH:MM" (dibulatkan ke menit terdekat).
#[allow(dead_code)]
pub fn format_hhmm(hours: f64) -> String {
    let total_minutes = (hours * 60.0).round() as i64;
    let m = total_minutes.rem_euclid(24 * 60);
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// Format sisa waktu (detik) menjadi "HH:MM:SS".
pub fn format_countdown(total_secs: i64) -> String {
    let s = total_secs.max(0);
    format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palembang() -> (NaiveDate, f64, f64, f64, f64) {
        (
            NaiveDate::from_ymd_opt(2026, 12, 22).unwrap(),
            -2.9146,
            104.7535,
            50.0,
            7.0,
        )
    }

    #[test]
    fn julian_day_meeus_reference() {
        // 2000-01-01 12:00 UT → JD 2451545.0 (J2000.0).
        let jd = julian_day(2000, 1, 1, 12.0);
        assert!((jd - 2_451_545.0).abs() < 1e-9, "jd = {jd}");
        // 1987-01-27 00:00 UT → JD 2446822.5 (contoh Meeus 7.a).
        let jd2 = julian_day(1987, 1, 27, 0.0);
        assert!((jd2 - 2_446_822.5).abs() < 1e-9, "jd2 = {jd2}");
    }

    #[test]
    fn sun_position_solstice_dec_2026() {
        // 22 Des 2026 ~ transit di Palembang: deklinasi sekitar -23.44°,
        // EoT sekitar +1.5 menit.
        let jd = julian_day(2026, 12, 22, 5.0);
        let sun = sun_position(jd);
        let dec = rad2deg(sun.dec_rad);
        assert!((dec - (-23.44)).abs() < 0.1, "deklinasi = {dec} derajat");
        assert!(sun.eot_min.abs() < 3.0, "eot = {}", sun.eot_min);
    }

    #[test]
    fn palembang_order_and_ihtiyat() {
        let (date, lat, lon, elev, tz) = palembang();
        let p = PrayerTimes::compute(date, lat, lon, elev, tz);

        // Urutan harus benar.
        assert!(p.imsak < p.subuh, "imsak < subuh");
        assert!(p.subuh < p.terbit, "subuh < terbit");
        assert!(p.terbit < p.syuruq, "terbit < syuruq");
        assert!(p.syuruq < p.dzuhur, "syuruq < dzuhur");
        assert!(p.dzuhur < p.ashar, "dzuhur < ashar");
        assert!(p.ashar < p.maghrib, "ashar < maghrib");
        assert!(p.maghrib < p.isya, "maghrib < isya");

        // Imsak = Subuh - 10 menit; Syuruq = Terbit + 15 menit.
        assert!(((p.subuh - p.imsak) * 60.0 - 10.0).abs() < 1e-9);
        assert!(((p.syuruq - p.terbit) * 60.0 - 15.0).abs() < 1e-9);

        // Rentang wajar untuk Palembang akhir Desember (WIB).
        assert!((4.3..4.7).contains(&p.subuh), "subuh = {}", format_hhmm(p.subuh));
        assert!((5.6..6.0).contains(&p.terbit), "terbit = {}", format_hhmm(p.terbit));
        assert!((11.8..12.2).contains(&p.dzuhur), "dzuhur = {}", format_hhmm(p.dzuhur));
        assert!((15.2..15.7).contains(&p.ashar), "ashar = {}", format_hhmm(p.ashar));
        assert!((17.9..18.4).contains(&p.maghrib), "maghrib = {}", format_hhmm(p.maghrib));
        assert!((19.2..19.8).contains(&p.isya), "isya = {}", format_hhmm(p.isya));
    }

    #[test]
    fn kemenag_reference_values_palembang() {
        // Referensi Aladhan method 20 (Kemenag) tanpa ihtiyat & tanpa dip:
        // Fajr 04:26, Sunrise 05:51, Dhuhr 11:59, Asr 15:26, Maghrib 18:08, Isha 19:24.
        // Setelah +ihtiyat 2 menit & dip 50 m (Terbit -1', Maghrib +1'):
        let (date, lat, lon, elev, tz) = palembang();
        let p = PrayerTimes::compute(date, lat, lon, elev, tz);
        assert_eq!(format_hhmm(p.imsak), "04:18");
        assert_eq!(format_hhmm(p.subuh), "04:28");
        assert_eq!(format_hhmm(p.terbit), "05:48");
        assert_eq!(format_hhmm(p.syuruq), "06:03");
        assert_eq!(format_hhmm(p.dzuhur), "12:01");
        assert_eq!(format_hhmm(p.ashar), "15:28");
        assert_eq!(format_hhmm(p.maghrib), "18:11");
        assert_eq!(format_hhmm(p.isya), "19:26");
    }

    #[test]
    fn validate_against_kemenag_reference_baturaja_and_jakarta() {
        // Referensi: Aladhan API method=20 (Kemenag RI), tanpa ihtiyat & tanpa dip elevasi.
        // Baturaja Timur, OKU (-4.12, 104.17, 50 m), 22 Des 2026:
        // Imsak 04:16, Fajr 04:26, Sunrise 05:51, Dhuhr 12:02, Asr 15:29,
        // Maghrib 18:13, Isha 19:28.
        // Dengan ihtiyat 2 mnt + dip 50 m (~1 mnt): Imsak = Fajr-8 = 04:18,
        // Subuh/Dzuhur/Ashar/Isya = referensi + 2 mnt, Terbit = Sunrise - 3 mnt,
        // Maghrib = referensi + 3 mnt.
        let p = PrayerTimes::compute(
            NaiveDate::from_ymd_opt(2026, 12, 22).unwrap(),
            -4.12,
            104.17,
            50.0,
            7.0,
        );
        assert_eq!(format_hhmm(p.imsak), "04:18");
        assert_eq!(format_hhmm(p.subuh), "04:28");
        assert_eq!(format_hhmm(p.terbit), "05:48");
        assert_eq!(format_hhmm(p.syuruq), "06:03");
        assert_eq!(format_hhmm(p.dzuhur), "12:04");
        assert_eq!(format_hhmm(p.ashar), "15:31");
        assert_eq!(format_hhmm(p.maghrib), "18:16");
        assert_eq!(format_hhmm(p.isya), "19:30");

        // Jakarta (-6.2088, 106.8456, 10 m), 21 Jun 2026:
        // Referensi Kemenag: Imsak 04:28, Fajr 04:38, Sunrise 06:01, Dhuhr 11:54,
        // Asr 15:16, Maghrib 17:47, Isha 19:02.
        let j = PrayerTimes::compute(
            NaiveDate::from_ymd_opt(2026, 6, 21).unwrap(),
            -6.2088,
            106.8456,
            10.0,
            7.0,
        );
        assert_eq!(format_hhmm(j.imsak), "04:30");
        assert_eq!(format_hhmm(j.subuh), "04:40");
        assert_eq!(format_hhmm(j.terbit), "05:59");
        assert_eq!(format_hhmm(j.dzuhur), "11:56");
        assert_eq!(format_hhmm(j.ashar), "15:18");
        assert_eq!(format_hhmm(j.maghrib), "17:50");
        assert_eq!(format_hhmm(j.isya), "19:04");
    }

    #[test]
    fn hanafi_ashar_is_later_than_syafii() {
        let (date, lat, lon, elev, tz) = palembang();
        let syafii = PrayerTimes::compute(date, lat, lon, elev, tz);
        let opts = HisabOptions {
            ashar_method: AsharMethod::Hanafi,
            ..HisabOptions::default()
        };
        let hanafi = PrayerTimes::compute_with(date, lat, lon, elev, tz, &opts);
        assert!(hanafi.ashar > syafii.ashar + 0.4, "hanafi = {}, syafii = {}", hanafi.ashar, syafii.ashar);
        // Waktu lain tidak terpengaruh.
        assert!((hanafi.subuh - syafii.subuh).abs() < 1e-12);
        assert!((hanafi.dzuhur - syafii.dzuhur).abs() < 1e-12);
        assert!((hanafi.maghrib - syafii.maghrib).abs() < 1e-12);
    }

    #[test]
    fn angles_and_minute_offsets_apply() {
        let (date, lat, lon, elev, tz) = palembang();
        let base = PrayerTimes::compute(date, lat, lon, elev, tz);

        // Offset manual: tiap waktu bergeser tepat sejumlah menit.
        let mut offsets_hours = [0.0; 8];
        offsets_hours[0] = -2.0 / 60.0;
        offsets_hours[1] = 3.0 / 60.0;
        offsets_hours[3] = 2.0 / 60.0;
        offsets_hours[4] = 1.0 / 60.0;
        offsets_hours[7] = -4.0 / 60.0;
        let opts = HisabOptions {
            offsets_hours,
            ..HisabOptions::default()
        };
        let shifted = PrayerTimes::compute_with(date, lat, lon, elev, tz, &opts);
        assert!(((base.imsak - 2.0 / 60.0) - shifted.imsak).abs() < 1e-9);
        assert!(((base.subuh + 3.0 / 60.0) - shifted.subuh).abs() < 1e-9);
        assert!(((base.syuruq + 2.0 / 60.0) - shifted.syuruq).abs() < 1e-9);
        assert!(((base.dzuhur + 1.0 / 60.0) - shifted.dzuhur).abs() < 1e-9);
        assert!(((base.isya - 4.0 / 60.0) - shifted.isya).abs() < 1e-9);
        assert!((base.maghrib - shifted.maghrib).abs() < 1e-9);

        // Sudut Subuh lebih dangkal (-18°) → Subuh lebih lambat (siang).
        let opts2 = HisabOptions {
            subuh_angle: -18.0,
            isya_angle: -17.0,
            ..HisabOptions::default()
        };
        let shallow = PrayerTimes::compute_with(date, lat, lon, elev, tz, &opts2);
        assert!(shallow.subuh > base.subuh + 0.05);
        assert!(shallow.isya < base.isya - 0.05);
    }

    #[test]
    fn dip_matches_formula() {
        assert!((dip_deg(0.0) - 0.0).abs() < 1e-12);
        assert!((dip_deg(50.0) - 0.0347 * 50.0_f64.sqrt()).abs() < 1e-12);
    }

    #[test]
    fn next_prayer_walks_through_the_day() {
        let p = PrayerTimes {
            imsak: 4.5,
            subuh: 4.7,
            terbit: 5.9,
            syuruq: 6.15,
            dzuhur: 12.0,
            ashar: 15.4,
            maghrib: 18.2,
            isya: 19.5,
        };

        let n = p.next_prayer(3.0);
        assert_eq!(n.name, "Subuh");
        assert_eq!(n.remaining_secs, (1.7 * 3600.0_f64).round() as i64);

        assert_eq!(p.next_prayer(4.8).name, "Dzuhur");
        assert_eq!(p.next_prayer(13.0).name, "Ashar");
        assert_eq!(p.next_prayer(16.0).name, "Maghrib");
        assert_eq!(p.next_prayer(18.5).name, "Isya");

        // Setelah Isya → Subuh besok.
        let after_isha = p.next_prayer(20.0);
        assert_eq!(after_isha.name, "Subuh");
        assert!((after_isha.time_hours - (p.subuh + 24.0)).abs() < 1e-12);
        assert_eq!(
            after_isha.remaining_secs,
            ((24.0 - 20.0 + 4.7) * 3600.0_f64).round() as i64
        );
    }

    #[test]
    fn countdown_format() {
        assert_eq!(format_countdown(0), "00:00:00");
        assert_eq!(format_countdown(59), "00:00:59");
        assert_eq!(format_countdown(61), "00:01:01");
        assert_eq!(format_countdown(3_661), "01:01:01");
        assert_eq!(format_countdown(86_399), "23:59:59");
        assert_eq!(format_countdown(-5), "00:00:00");
    }

    #[test]
    fn hhmm_format() {
        assert_eq!(format_hhmm(4.4833), "04:29");
        assert_eq!(format_hhmm(19.5), "19:30");
        assert_eq!(format_hhmm(24.0), "00:00");
        assert_eq!(format_hhmm(25.25), "01:15");
    }
}
