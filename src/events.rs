//! Hari libur nasional Indonesia + event Google Calendar (Gmail) via ICS/iCal.
//!
//! - Hari libur diambil dari kalender publik Google "Hari libur di Indonesia"
//!   dan memiliki fallback offline bawaan (`assets/holidays_id.json`).
//! - Event lain diambil dari URL rahasia iCal Google Calendar pengguna
//!   (`https://calendar.google.com/calendar/ical/.../private-.../basic.ics`),
//!   mendukung `webcal://` dan ICS publik.
//! - Semua hasil di-cache di `~/.cache/muslim_widget_events.json` sehingga
//!   widget tetap menampilkan data terakhir saat offline.

use chrono::{Datelike, Duration, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use crate::paths;
use std::time::{Duration as StdDuration, SystemTime, UNIX_EPOCH};

/// Kalender publik Google: Hari libur di Indonesia.
pub const HOLIDAY_ICS_URL: &str = "https://calendar.google.com/calendar/ical/id.indonesian%23holiday%40group.v.calendar.google.com/public/basic.ics";

const BUNDLED_HOLIDAYS: &str = include_str!("../assets/holidays_id.json");
const MAX_ICS_BYTES: u64 = 4_000_000;

/// Sumber event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventSource {
    Holiday,
    Gcal,
}

/// Satu event pada tanggal tertentu (`YYYY-MM-DD`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub date: String,
    pub title: String,
    pub source: EventSource,
}

impl Event {
    pub fn date_naive(&self) -> Option<NaiveDate> {
        NaiveDate::parse_from_str(&self.date, "%Y-%m-%d").ok()
    }
}

/// Hasil fetch di background thread.
#[derive(Debug)]
pub struct FetchResult {
    pub fetched_at: i64,
    pub holiday: Option<Result<Vec<Event>, String>>,
    pub gcal: Option<Result<Vec<Event>, String>>,
}

#[derive(Debug, Serialize, Deserialize)]
struct CacheFile {
    fetched_at: i64,
    events: Vec<Event>,
}

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// `~/.cache/muslim_widget_events.json`
pub fn cache_path() -> PathBuf {
    paths::cache_file("muslim_widget_events.json")
}

/// Muat cache event; mengembalikan `(events, fetched_at)`.
pub fn load_cache() -> (Vec<Event>, i64) {
    let Ok(raw) = fs::read_to_string(cache_path()) else {
        return (Vec::new(), 0);
    };
    let Ok(cache) = serde_json::from_str::<CacheFile>(&raw) else {
        return (Vec::new(), 0);
    };
    (cache.events, cache.fetched_at)
}

/// Simpan cache event secara atomik.
pub fn save_cache(fetched_at: i64, events: &[Event]) {
    let path = cache_path();
    let Some(parent) = path.parent() else {
        return;
    };
    if fs::create_dir_all(parent).is_err() {
        return;
    }
    let cache = CacheFile {
        fetched_at,
        events: events.to_vec(),
    };
    if let Ok(json) = serde_json::to_string_pretty(&cache) {
        let tmp = path.with_extension("json.tmp");
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, &path);
        }
    }
}

/// Hari libur bawaan (offline fallback) untuk 2025–2027.
pub fn bundled_holidays() -> Vec<Event> {
    serde_json::from_str::<Vec<Event>>(BUNDLED_HOLIDAYS).unwrap_or_default()
}

/// Normalisasi URL: `webcal://` → `https://`, trim spasi.
pub fn normalize_url(input: &str) -> String {
    let s = input.trim();
    if let Some(rest) = s.strip_prefix("webcal://") {
        format!("https://{rest}")
    } else {
        s.to_string()
    }
}

fn fetch_ics(url: &str, source: EventSource) -> Result<Vec<Event>, String> {
    let url = normalize_url(url);
    if url.is_empty() {
        return Err("URL iCal kosong".to_string());
    }
    let agent = ureq::builder().timeout(StdDuration::from_secs(12)).build();
    let resp = agent
        .get(&url)
        .call()
        .map_err(|e| format!("HTTP gagal: {e}"))?;
    let mut text = String::new();
    resp.into_reader()
        .take(MAX_ICS_BYTES)
        .read_to_string(&mut text)
        .map_err(|e| format!("gagal membaca respons: {e}"))?;
    let events = parse_ics(&text, source);
    if events.is_empty() {
        return Err("tidak ada event yang bisa dibaca dari ICS".to_string());
    }
    Ok(events)
}

/// Ambil seluruh event yang diminta (hari libur & Gmail Calendar).
pub fn fetch_all(holidays_enabled: bool, gcal_enabled: bool, gcal_url: &str) -> FetchResult {
    let holiday = if holidays_enabled {
        Some(fetch_ics(HOLIDAY_ICS_URL, EventSource::Holiday))
    } else {
        None
    };
    let gcal = if gcal_enabled && !gcal_url.trim().is_empty() {
        Some(fetch_ics(gcal_url, EventSource::Gcal))
    } else {
        None
    };
    FetchResult {
        fetched_at: now_unix(),
        holiday,
        gcal,
    }
}

/// Parse ICS menggunakan rentang tampilan default (45 hari ke belakang s.d.
/// 550 hari ke depan dari hari ini).
pub fn parse_ics(text: &str, source: EventSource) -> Vec<Event> {
    let today = Local::now().date_naive();
    let start = today - Duration::days(45);
    let end = today + Duration::days(550);
    parse_ics_range(text, source, start, end)
}

/// Parse teks ICS menjadi daftar event (mendukung line folding, escape,
/// all-day/datetime, dan RRULE dasar: DAILY/WEEKLY/MONTHLY/YEARLY + INTERVAL,
/// COUNT, UNTIL, BYDAY).
pub fn parse_ics_range(
    text: &str,
    source: EventSource,
    range_start: NaiveDate,
    range_end: NaiveDate,
) -> Vec<Event> {
    // Unfold baris lanjutan (diawali spasi/tab).
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<String> = Vec::new();
    for raw in normalized.split('\n') {
        if raw.starts_with(' ') || raw.starts_with('\t') {
            if let Some(last) = lines.last_mut() {
                last.push_str(&raw[1..]);
            }
        } else {
            lines.push(raw.to_string());
        }
    }

    let mut out: Vec<Event> = Vec::new();
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut in_event = false;
    let mut ev_lines: Vec<&str> = Vec::new();
    for line in &lines {
        let l = line.trim_end();
        if l == "BEGIN:VEVENT" {
            in_event = true;
            ev_lines.clear();
        } else if l == "END:VEVENT" {
            if in_event {
                for ev in parse_event(&ev_lines, source, range_start, range_end) {
                    let key = (ev.date.clone(), ev.title.clone());
                    if seen.insert(key) {
                        out.push(ev);
                    }
                }
            }
            in_event = false;
            ev_lines.clear();
        } else if in_event {
            ev_lines.push(l);
        }
    }
    out.sort_by(|a, b| a.date.cmp(&b.date).then(a.title.cmp(&b.title)));
    out
}

fn unescape_ics(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') | Some('N') => out.push('\n'),
                Some(',') => out.push(','),
                Some(';') => out.push(';'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out.trim().replace('\n', " · ")
}

fn parse_date_prefix(value: &str) -> Option<NaiveDate> {
    let digits: String = value.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.len() < 8 {
        return None;
    }
    NaiveDate::parse_from_str(&digits[..8], "%Y%m%d").ok()
}

fn parse_event(
    ev_lines: &[&str],
    source: EventSource,
    range_start: NaiveDate,
    range_end: NaiveDate,
) -> Vec<Event> {
    let mut dtstart: Option<NaiveDate> = None;
    let mut summary = String::new();
    let mut rrule = String::new();

    for line in ev_lines {
        let Some((left, value)) = line.split_once(':') else {
            continue;
        };
        let prop = left.split(';').next().unwrap_or("").trim().to_ascii_uppercase();
        match prop.as_str() {
            "DTSTART" => dtstart = parse_date_prefix(value.trim()),
            "SUMMARY" => summary = unescape_ics(value),
            "RRULE" => rrule = value.trim().to_string(),
            _ => {}
        }
    }
    let Some(start) = dtstart else {
        return Vec::new();
    };
    if summary.is_empty() {
        return Vec::new();
    }

    let dates = if rrule.is_empty() {
        if start >= range_start && start <= range_end {
            vec![start]
        } else {
            Vec::new()
        }
    } else {
        expand_rrule(start, &rrule, range_start, range_end)
    };

    dates
        .into_iter()
        .map(|d| Event {
            date: d.format("%Y-%m-%d").to_string(),
            title: summary.clone(),
            source,
        })
        .collect()
}

fn weekday_from_code(code: &str) -> Option<chrono::Weekday> {
    use chrono::Weekday::*;
    match code {
        "MO" => Some(Mon),
        "TU" => Some(Tue),
        "WE" => Some(Wed),
        "TH" => Some(Thu),
        "FR" => Some(Fri),
        "SA" => Some(Sat),
        "SU" => Some(Sun),
        _ => None,
    }
}

fn expand_rrule(
    start: NaiveDate,
    rrule: &str,
    range_start: NaiveDate,
    range_end: NaiveDate,
) -> Vec<NaiveDate> {
    let mut freq = String::new();
    let mut interval: i64 = 1;
    let mut count: Option<usize> = None;
    let mut until: Option<NaiveDate> = None;
    let mut byday: Vec<chrono::Weekday> = Vec::new();

    for part in rrule.split(';') {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        match k.trim().to_ascii_uppercase().as_str() {
            "FREQ" => freq = v.trim().to_ascii_uppercase(),
            "INTERVAL" => interval = v.trim().parse::<i64>().unwrap_or(1).max(1),
            "COUNT" => count = v.trim().parse::<usize>().ok(),
            "UNTIL" => until = parse_date_prefix(v.trim()),
            "BYDAY" => {
                for token in v.split(',') {
                    let t = token.trim();
                    if t.len() < 2 {
                        continue;
                    }
                    let code = &t[t.len() - 2..];
                    if let Some(wd) = weekday_from_code(&code.to_ascii_uppercase()) {
                        if !byday.contains(&wd) {
                            byday.push(wd);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    let mut out: Vec<NaiveDate> = Vec::new();
    let mut generated: usize = 0;
    let mut max_iterations: usize = 6000;

    let push = |d: NaiveDate, generated: &mut usize, out: &mut Vec<NaiveDate>| -> bool {
        if d < start {
            return true;
        }
        if let Some(u) = until {
            if d > u {
                return false;
            }
        }
        *generated += 1;
        if d >= range_start && d <= range_end {
            out.push(d);
        }
        if let Some(c) = count {
            if *generated >= c {
                return false;
            }
        }
        true
    };

    match freq.as_str() {
        "YEARLY" => {
            let mut year = start.year();
            while year <= range_end.year() + 1 && max_iterations > 0 {
                max_iterations -= 1;
                if ((year - start.year()) as i64) % interval == 0 {
                    if let Some(d) = NaiveDate::from_ymd_opt(year, start.month(), start.day()) {
                        if !push(d, &mut generated, &mut out) {
                            break;
                        }
                    }
                }
                year += 1;
            }
        }
        "MONTHLY" => {
            let mut idx: i64 = 0;
            loop {
                if max_iterations == 0 {
                    break;
                }
                max_iterations -= 1;
                let total = start.year() as i64 * 12 + (start.month() as i64 - 1) + idx * interval;
                let y = (total / 12) as i32;
                let m = (total % 12) as u32 + 1;
                if let Some(first) = NaiveDate::from_ymd_opt(y, m, 1) {
                    if first > range_end {
                        break;
                    }
                    let last_day = first
                        .with_day(1)
                        .and_then(|f| f.checked_add_months(chrono::Months::new(1)))
                        .map(|nf| (nf - Duration::days(1)).day())
                        .unwrap_or(28);
                    if start.day() <= last_day {
                        if let Some(d) = NaiveDate::from_ymd_opt(y, m, start.day()) {
                            if !push(d, &mut generated, &mut out) {
                                break;
                            }
                        }
                    }
                } else {
                    break;
                }
                idx += 1;
            }
        }
        "WEEKLY" => {
            let week_start = start - Duration::days(start.weekday().num_days_from_monday() as i64);
            let days: Vec<chrono::Weekday> = if byday.is_empty() {
                vec![start.weekday()]
            } else {
                byday.clone()
            };
            let mut ws = week_start;
            loop {
                if max_iterations == 0 || ws > range_end {
                    break;
                }
                max_iterations -= 1;
                let mut stop = false;
                let mut sorted = days.clone();
                sorted.sort_by_key(|d| d.num_days_from_monday());
                for wd in sorted {
                    let d = ws + Duration::days(wd.num_days_from_monday() as i64);
                    if d >= start && d <= range_end && !push(d, &mut generated, &mut out) {
                        stop = true;
                        break;
                    }
                }
                if stop {
                    break;
                }
                ws += Duration::days(7 * interval);
            }
        }
        "DAILY" => {
            let mut d = start;
            loop {
                if max_iterations == 0 || d > range_end {
                    break;
                }
                max_iterations -= 1;
                if !push(d, &mut generated, &mut out) {
                    break;
                }
                d += Duration::days(interval);
            }
        }
        _ => {
            if start >= range_start && start <= range_end {
                out.push(start);
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn bundled_holidays_cover_2026() {
        let ev = bundled_holidays();
        assert!(ev.len() > 50);
        let natal = ev
            .iter()
            .find(|e| e.date == "2026-12-25")
            .expect("Natal 2026 ada");
        assert!(natal.title.to_lowercase().contains("natal"));
        assert_eq!(natal.source, EventSource::Holiday);
    }

    #[test]
    fn cache_path_in_home_cache() {
        assert_eq!(
            cache_path().file_name().and_then(|s| s.to_str()),
            Some("muslim_widget_events.json")
        );
        #[cfg(target_os = "linux")]
        assert!(cache_path().ends_with(".cache/muslim_widget_events.json"));
    }

    #[test]
    fn normalize_webcal() {
        assert_eq!(
            normalize_url(" webcal://example.com/cal.ics "),
            "https://example.com/cal.ics"
        );
        assert_eq!(
            normalize_url("https://example.com/cal.ics"),
            "https://example.com/cal.ics"
        );
    }

    #[test]
    fn parse_single_and_folded_events() {
        let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20261225\r\nSUMMARY:Hari Raya\\, Natal\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART:20261231T170000Z\r\nSUMMARY:Malam\r\n  Tahun Baru\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let ev = parse_ics_range(ics, EventSource::Gcal, d(2026, 12, 1), d(2026, 12, 31));
        assert_eq!(ev.len(), 2);
        assert_eq!(ev[0].date, "2026-12-25");
        assert_eq!(ev[0].title, "Hari Raya, Natal");
        assert_eq!(ev[1].date, "2026-12-31");
        assert_eq!(ev[1].title, "Malam Tahun Baru");
        assert_eq!(ev[0].source, EventSource::Gcal);
    }

    #[test]
    fn expand_yearly_rrule() {
        let ics = "BEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20261225\r\nRRULE:FREQ=YEARLY;COUNT=2\r\nSUMMARY:Natal\r\nEND:VEVENT\r\n";
        let ev = parse_ics_range(ics, EventSource::Gcal, d(2026, 1, 1), d(2029, 12, 31));
        assert_eq!(ev.len(), 2);
        assert_eq!(ev[0].date, "2026-12-25");
        assert_eq!(ev[1].date, "2027-12-25");
    }

    #[test]
    #[ignore = "uji jaringan manual: fetch ICS publik Google sebagai sumber Gmail Calendar"]
    fn live_fetch_gcal_public_calendar() {
        let ev = fetch_ics(HOLIDAY_ICS_URL, EventSource::Gcal).expect("fetch ICS publik");
        assert!(ev.len() > 10, "event = {}", ev.len());
        assert!(ev.iter().all(|e| e.source == EventSource::Gcal));
        assert!(ev.iter().any(|e| e.date == "2026-12-25"));
    }

    #[test]
    fn expand_weekly_byday_with_count() {
        let ics = "BEGIN:VEVENT\r\nDTSTART:20261201T090000Z\r\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4\r\nSUMMARY:Kerja\r\nEND:VEVENT\r\n";
        // 1 Des 2026 = Selasa → MO/WE pertama: 2 Des (Rabu), 7 Des (Senin), 9 Des (Rabu), 14 Des (Senin).
        let ev = parse_ics_range(ics, EventSource::Gcal, d(2026, 12, 1), d(2026, 12, 31));
        let dates: Vec<&str> = ev.iter().map(|e| e.date.as_str()).collect();
        assert_eq!(dates, vec!["2026-12-02", "2026-12-07", "2026-12-09", "2026-12-14"]);
    }
}
