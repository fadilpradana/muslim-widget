//! Muslim Widget — widget desktop Linux (X11) / Windows / macOS + indikator
//! top bar GNOME (Linux) + notifikasi salat + jendela Pengaturan 7 tab.
//!
//! Arsitektur single-instance:
//! - `muslim-widget` (tanpa argumen) → widget di desktop + layanan latar.
//! - `muslim-widget --settings` → jendela Pengaturan (widget ikut dinyalakan
//!   bila belum berjalan, sesuai preferensi "Tampilkan widget di desktop").
//! - `muslim-widget --refresh-location` → paksa perbarui lokasi di latar.
//! - `muslim-widget --test-notification` → kirim satu notifikasi uji coba.
//! Semua invokasi berikutnya diteruskan ke proses utama via `HANDLES_COMMAND_LINE`.

mod config;
mod events;
mod hijri;
mod hisab;
mod icons;
mod location;
mod notify;
mod paths;
mod platform;
mod settings;
mod status;
mod theme;
mod update;
#[cfg(target_os = "linux")]
mod x11;

use chrono::{DateTime, Datelike, Local, Timelike};
use config::{format_hhmm_sep, Config, LocationMode, WidgetPosition};
use events::{Event, EventSource, FetchResult};
use gtk::gio::prelude::*;
use gtk::prelude::*;
use gtk::{gio, glib};
use gtk4 as gtk;
use hisab::{HisabOptions, NextPrayer, PrayerTimes};
use location::Location;
use notify::NotifiedStore;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;
use status::{StatusFile, StatusRow};

const APP_ID: &str = "com.muslimwidget.desktop";
const ROW_NAMES: [&str; 8] = [
    "Imsak", "Subuh", "Terbit", "Syuruq", "Dzuhur", "Ashar", "Maghrib", "Isya",
];

/// Widget baris jadwal (ikon + nama + jam).
pub struct RowWidgets {
    pub container: gtk::Box,
    pub icon: gtk::Image,
    pub name: gtk::Label,
    pub time: gtk::Label,
}

/// Satu sel tanggal pada kalender gabungan Hijriah–Masehi.
pub struct CalCell {
    pub container: gtk::Box,
    pub greg: gtk::Label,
    pub hijri: gtk::Label,
    pub dot: gtk::Label,
}

/// Handle UI widget wallpaper.
pub struct WidgetUi {
    pub window: gtk::ApplicationWindow,
    pub card: gtk::Box,
    pub title_label: gtk::Label,
    pub loc_label: gtk::Label,
    pub hijri_label: gtk::Label,
    pub cd_box: gtk::Box,
    pub cd_icon: gtk::Image,
    pub cd_title: gtk::Label,
    pub cd_time: gtk::Label,
    pub rows: Vec<RowWidgets>,
    pub cal_box: gtk::Box,
    pub cal_title: gtk::Label,
    pub cal_sub: gtk::Label,
    pub cal_cells: Vec<CalCell>,
    pub cal_agenda: gtk::Box,
    #[allow(dead_code)]
    pub move_action: gio::SimpleAction,
    #[allow(dead_code)]
    pub popover: gtk::PopoverMenu,
}

/// Seluruh state runtime aplikasi (hanya disentuh dari main thread).
pub struct AppState {
    pub cfg: Config,
    /// Lokasi hasil deteksi otomatis (cache / ip-api / fallback).
    pub auto_location: Location,
    /// Lokasi efektif sesuai mode (Auto vs Manual).
    pub location: Location,
    pub times: PrayerTimes,
    pub date: chrono::NaiveDate,
    pub next: NextPrayer,
    pub move_mode: bool,
    /// Posisi hasil drag manual; `None` = ikut preset posisi + margin.
    pub pos_override: Option<(i32, i32)>,
    pub widget: Option<WidgetUi>,
    pub settings_ui: Option<Rc<settings::SettingsUi>>,
    pub loc_tx: mpsc::Sender<Location>,
    pub loc_rx: mpsc::Receiver<Location>,
    pub loc_fetching: bool,
    pub last_auto_fetch: i64,
    pub last_status: Option<String>,
    pub events: Vec<Event>,
    pub events_status: String,
    pub events_tx: mpsc::Sender<FetchResult>,
    pub events_rx: mpsc::Receiver<FetchResult>,
    pub events_fetching: bool,
    pub last_events_fetch: i64,
    pub notified: NotifiedStore,
    pub css_provider: gtk::CssProvider,
    // Update aplikasi
    pub app: gtk::Application,
    pub update_tx: mpsc::Sender<update::UpdateMsg>,
    pub update_rx: mpsc::Receiver<update::UpdateMsg>,
    pub update_checking: bool,
    pub update_installing: bool,
    pub update_status: String,
    pub update_info: Option<update::ReleaseInfo>,
    pub update_state: update::UpdateState,
    pub last_update_check: i64,
    // Status drag
    pub drag_origin: Option<(i32, i32)>,
    pub drag_pointer_start: Option<(i32, i32)>,
    pub drag_active: bool,
    pub drag_moved: bool,
    pub tick_count: u32,
}

/// Jenis perubahan dari jendela Pengaturan.
#[derive(Debug, Clone, Copy)]
pub struct SettingsChange {
    /// Letakkan ulang widget (ukuran kartu mungkin berubah).
    pub reposition: bool,
    /// Hapus posisi hasil drag sehingga preset + margin dipakai lagi.
    pub reset_override: bool,
}

impl SettingsChange {
    pub const NONE: SettingsChange = SettingsChange {
        reposition: false,
        reset_override: false,
    };
    pub const RELAYOUT: SettingsChange = SettingsChange {
        reposition: true,
        reset_override: false,
    };
    pub const REPOSITION: SettingsChange = SettingsChange {
        reposition: true,
        reset_override: true,
    };
}

impl AppState {
    /// Hitung ulang lokasi efektif, jadwal sholat, dan sholat wajib berikutnya.
    pub fn recompute(&mut self) {
        self.location = match self.cfg.location_mode {
            LocationMode::Auto => self.auto_location.clone(),
            LocationMode::Manual => Location::manual(
                &self.cfg.manual_location.name,
                self.cfg.manual_location.lat,
                self.cfg.manual_location.lon,
                self.cfg.manual_location.elevation_m,
            ),
        };
        let now = Local::now();
        self.date = now.date_naive();
        let opts = HisabOptions {
            ashar_method: self.cfg.ashar_method,
            subuh_angle: self.cfg.subuh_angle,
            isya_angle: self.cfg.isya_angle,
            offsets_hours: self.cfg.offsets.to_hours(),
        };
        let tz = Location::timezone_offset_hours();
        let loc = &self.location;
        self.times = PrayerTimes::compute_with(
            self.date,
            loc.lat,
            loc.lon,
            loc.elevation_m,
            tz,
            &opts,
        );
        self.next = self.times.next_prayer(local_hours(&now));
    }

    /// Terapkan tema (CSS) + perbarui seluruh teks, ikon, highlight, dan
    /// visibilitas baris di widget sesuai config & jadwal terkini.
    pub fn refresh_ui(&mut self) {
        self.css_provider.load_from_string(&theme::css(&self.cfg));

        let now = Local::now();
        self.next = self.times.next_prayer(local_hours(&now));

        let sep = self.cfg.time_separator;
        let rows_data = self.times.rows();
        let next_name = self.next.name;
        let normal_color = theme::icon_normal(&self.cfg);
        let accent_color = self.cfg.accent_color.clone();
        let show_imsak = self.cfg.show_imsak;
        let show_terbit = self.cfg.show_terbit;
        let show_syuruq = self.cfg.show_syuruq;
        let show_widget = self.cfg.show_widget;
        let show_title = self.cfg.show_title;
        let show_hijri = self.cfg.show_hijri;
        let show_calendar = self.cfg.show_calendar;
        let show_countdown = self.cfg.show_countdown;
        let hijri_text = hijri::format_id(self.date, self.cfg.hijri_offset_days);
        let move_mode = self.move_mode;

        let Some(w) = &self.widget else {
            return;
        };

        w.title_label.set_visible(show_title);
        w.loc_label.set_label(&self.location.label);
        w.loc_label.set_tooltip_text(Some(&format!(
            "{}, elevasi {:.0} m",
            self.location.label, self.location.elevation_m
        )));
        w.hijri_label.set_label(&hijri_text);
        w.hijri_label.set_visible(show_hijri);

        for (i, row) in w.rows.iter().enumerate() {
            let (name, hours) = rows_data[i];
            row.name.set_label(name);
            row.time.set_label(&format_hhmm_sep(hours, sep));

            let is_next = name == next_name;
            if is_next {
                row.container.add_css_class("next");
            } else {
                row.container.remove_css_class("next");
            }
            let color = if is_next {
                accent_color.as_str()
            } else {
                normal_color.as_str()
            };
            if let Some(tex) = icons::texture(icons::key_for_name(name), color) {
                row.icon.set_paintable(Some(&tex));
            }

            let visible = match name {
                "Imsak" => show_imsak,
                "Terbit" => show_terbit,
                "Syuruq" => show_syuruq,
                _ => true,
            };
            row.container.set_visible(visible);
        }

        w.cd_title.set_label(&format!("Menuju {next_name}"));
        if let Some(tex) = icons::texture(icons::key_for_name(next_name), &accent_color) {
            w.cd_icon.set_paintable(Some(&tex));
        }
        w.cd_time
            .set_label(&hisab::format_countdown(self.next.remaining_secs));
        w.cd_box.set_visible(show_countdown);

        // Kalender gabungan Hijriah–Masehi satu bulan (bulan Gregorian berjalan).
        w.cal_box.set_visible(show_calendar);
        if show_calendar {
            update_calendar(
                w,
                self.date,
                self.cfg.hijri_offset_days,
                &self.cfg,
                &self.events,
            );
        }

        if move_mode {
            w.card.add_css_class("move-mode");
        } else {
            w.card.remove_css_class("move-mode");
        }

        // Tampilkan / sembunyikan widget desktop sesuai preferensi. Saat
        // disembunyikan, proses tetap berjalan untuk top bar & notifikasi.
        if show_widget {
            if !w.window.is_visible() {
                w.window.present();
                let win = w.window.clone();
                glib::timeout_add_local_once(Duration::from_millis(120), move || {
                    platform::set_widget_states(&win);
                });
            }
        } else if w.window.is_visible() {
            w.window.set_visible(false);
        }
    }

    /// Letakkan widget di posisi hasil drag (bila ada) atau preset + margin
    /// di dalam workarea (di luar top bar/dock).
    pub fn position_widget(&mut self) {
        let Some(w) = &self.widget else {
            return;
        };
        if !w.window.is_visible() {
            return;
        }
        let (ww, wh) = platform::window_size(&w.window).unwrap_or((320, 440));
        let wa = platform::workarea().unwrap_or(platform::WorkArea {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        });

        let (x, y) = if let Some((ox, oy)) = self.pos_override {
            (ox, oy)
        } else {
            compute_widget_position(
                self.cfg.position,
                wa,
                ww,
                wh,
                self.cfg.margin_x.max(0),
                self.cfg.margin_y.max(0),
            )
        };
        let _ = platform::move_window(&w.window, x, y);
    }

    /// Susun & tulis file status untuk ekstensi top bar (hanya bila berubah).
    pub fn write_status(&mut self) {
        let sep = self.cfg.time_separator;
        let next_name = self.next.name;
        let all_times = self
            .times
            .rows()
            .iter()
            .map(|(name, hours)| StatusRow {
                name: name.to_string(),
                time: format_hhmm_sep(*hours, sep),
                is_next: *name == next_name,
                wajib: !matches!(*name, "Imsak" | "Terbit" | "Syuruq"),
            })
            .collect();
        let hijri_date = if self.cfg.show_hijri {
            hijri::format_id(self.date, self.cfg.hijri_offset_days)
        } else {
            String::new()
        };
        let today_key = self.date.format("%Y-%m-%d").to_string();
        let mut today_events: Vec<String> = active_events(&self.cfg, &self.events)
            .into_iter()
            .filter(|e| e.date == today_key)
            .map(|e| e.title.clone())
            .collect();
        today_events.dedup();
        let sf = StatusFile {
            next_name: next_name.to_string(),
            next_time: format_hhmm_sep(self.next.time_hours, sep),
            countdown: hisab::format_countdown(self.next.remaining_secs),
            location: self.location.label.clone(),
            hijri_date,
            popup_opacity: self.cfg.popup_opacity,
            today_events,
            all_times,
        };
        let Ok(json) = serde_json::to_string(&sf) else {
            return;
        };
        if self.last_status.as_deref() == Some(json.as_str()) {
            return;
        }
        if status::write_status(&sf) {
            self.last_status = Some(json);
        }
    }
}

/// Hitung koordinat pojok kiri atas widget di dalam workarea untuk posisi preset.
pub fn compute_widget_position(
    pos: WidgetPosition,
    wa: platform::WorkArea,
    ww: i32,
    wh: i32,
    mx: i32,
    my: i32,
) -> (i32, i32) {
    let max_x = wa.x + (wa.w - ww).max(0);
    let max_y = wa.y + (wa.h - wh).max(0);
    let left = wa.x + mx;
    let right = wa.x + wa.w - ww - mx;
    let top = wa.y + my;
    let bottom = wa.y + wa.h - wh - my;
    let mid_x = wa.x + (wa.w - ww) / 2;
    let mid_y = wa.y + (wa.h - wh) / 2;
    let (x, y) = match pos {
        WidgetPosition::TopRight => (right, top),
        WidgetPosition::TopLeft => (left, top),
        WidgetPosition::MiddleRight => (right, mid_y),
        WidgetPosition::Center => (mid_x, mid_y),
        WidgetPosition::MiddleLeft => (left, mid_y),
        WidgetPosition::BottomRight => (right, bottom),
        WidgetPosition::BottomLeft => (left, bottom),
    };
    (x.clamp(wa.x, max_x), y.clamp(wa.y, max_y))
}

/// Event yang aktif ditampilkan sesuai preferensi pengguna.
pub fn active_events<'a>(cfg: &Config, events: &'a [Event]) -> Vec<&'a Event> {
    let gcal_on = cfg.gcal_enabled && !cfg.gcal_ics_url.trim().is_empty();
    events
        .iter()
        .filter(|e| match e.source {
            EventSource::Holiday => cfg.show_holidays,
            EventSource::Gcal => gcal_on,
        })
        .collect()
}

const SHORT_MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

/// Perbarui grid kalender gabungan untuk bulan Gregorian dari `date`.
fn update_calendar(
    w: &WidgetUi,
    date: chrono::NaiveDate,
    hijri_offset: i32,
    cfg: &Config,
    events: &[Event],
) {
    let year = date.year();
    let month = date.month();
    let (title, sub) = hijri::month_span_label(year, month, hijri_offset);
    w.cal_title.set_label(&title);
    w.cal_sub.set_label(&sub);

    let Some(first) = chrono::NaiveDate::from_ymd_opt(year, month, 1) else {
        return;
    };
    let days = hijri::days_in_month(year, month) as i32;
    let lead = first.weekday().num_days_from_monday() as i32;

    // Peta event aktif per tanggal (YYYY-MM-DD).
    let visible_events = active_events(cfg, events);
    let mut by_date: std::collections::HashMap<&str, Vec<&Event>> =
        std::collections::HashMap::new();
    for ev in &visible_events {
        by_date.entry(ev.date.as_str()).or_default().push(*ev);
    }

    for (idx, cell) in w.cal_cells.iter().enumerate() {
        let day_index = idx as i32 - lead;
        if day_index >= 0 && day_index < days {
            let cell_date = first + chrono::Duration::days(day_index as i64);
            let key = cell_date.format("%Y-%m-%d").to_string();
            let h = hijri::from_gregorian(cell_date, hijri_offset);
            cell.greg.set_label(&format!("{}", day_index + 1));
            cell.hijri.set_label(&format!("{}", h.day));
            if cell_date == date {
                cell.container.add_css_class("cal-today");
            } else {
                cell.container.remove_css_class("cal-today");
            }
            cell.dot.remove_css_class("cal-dot-holiday");
            cell.dot.remove_css_class("cal-dot-event");
            if let Some(evs) = by_date.get(key.as_str()) {
                cell.dot.set_label("●");
                let has_gcal = evs.iter().any(|e| e.source == EventSource::Gcal);
                if has_gcal {
                    cell.dot.add_css_class("cal-dot-event");
                } else {
                    cell.dot.add_css_class("cal-dot-holiday");
                }
                let tip: Vec<String> = evs
                    .iter()
                    .take(6)
                    .map(|e| e.title.clone())
                    .collect();
                cell.container.set_tooltip_text(Some(&tip.join(" · ")));
            } else {
                cell.dot.set_label(" ");
                cell.container.set_tooltip_text(None);
            }
            cell.container.set_visible(true);
        } else {
            cell.container.remove_css_class("cal-today");
            cell.dot.set_label(" ");
            cell.container.set_tooltip_text(None);
            cell.container.set_visible(false);
        }
    }

    // Agenda: event & hari libur mulai hari ini s.d. akhir bulan tampilan.
    if let Some(child) = w.cal_agenda.first_child() {
        let mut c = Some(child);
        while let Some(node) = c {
            let next = node.next_sibling();
            w.cal_agenda.remove(&node);
            c = next;
        }
    }
    w.cal_agenda.set_visible(cfg.show_agenda);
    if cfg.show_agenda {
        let month_end = chrono::NaiveDate::from_ymd_opt(year, month, days as u32)
            .unwrap_or(date);
        let mut upcoming: Vec<&Event> = visible_events
            .iter()
            .filter_map(|e| e.date_naive().map(|d| (d, *e)))
            .filter(|(d, _)| *d >= date && *d <= month_end)
            .map(|(_, e)| e)
            .collect();
        upcoming.sort_by(|a, b| a.date.cmp(&b.date).then(a.title.cmp(&b.title)));
        upcoming.dedup_by(|a, b| a.date == b.date && a.title == b.title);
        for ev in upcoming.into_iter().take(5) {
            let Some(d) = ev.date_naive() else {
                continue;
            };
            let label = gtk::Label::new(Some(&format!(
                "{} {} · {}",
                d.day(),
                SHORT_MONTHS[(d.month().clamp(1, 12) - 1) as usize],
                ev.title
            )));
            label.add_css_class("cal-agenda-item");
            if ev.source == EventSource::Holiday {
                label.add_css_class("cal-agenda-holiday");
            }
            label.set_halign(gtk::Align::Start);
            label.set_xalign(0.0);
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            label.set_tooltip_text(Some(&ev.title));
            w.cal_agenda.append(&label);
        }
    }
}

/// Jam lokal desimal (0.0–24.0) dari `DateTime<Local>`.
fn local_hours(now: &DateTime<Local>) -> f64 {
    let t = now.time();
    let secs = t.num_seconds_from_midnight() as f64 + t.nanosecond() as f64 / 1_000_000_000.0;
    secs / 3600.0
}

/// Default tampilan widget (sebelum `refresh_ui` pertama).
fn build_widget(app: &gtk::Application, shared: &Rc<RefCell<AppState>>) {
    let window = gtk::ApplicationWindow::new(app);
    window.set_title(Some("Muslim Widget"));
    window.set_decorated(false);
    window.set_resizable(false);
    window.set_hide_on_close(true);
    window.add_css_class("widget-window");

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
    card.add_css_class("card");
    root.append(&card);
    window.set_child(Some(&root));

    // ── Header: judul saja (tanpa tombol × / ↻) ──────────────────
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    header.add_css_class("header");
    let title = gtk::Label::new(Some("Jadwal Salat"));
    title.add_css_class("title");
    title.set_halign(gtk::Align::Start);
    title.set_hexpand(true);
    header.append(&title);
    card.append(&header);

    // ── Lokasi ───────────────────────────────────────────────────
    let loc_label = gtk::Label::new(Some("Memuat lokasi…"));
    loc_label.add_css_class("loc");
    loc_label.set_halign(gtk::Align::Start);
    loc_label.set_hexpand(true);
    loc_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    loc_label.set_max_width_chars(34);
    card.append(&loc_label);

    // ── Tanggal Hijriah (opsional) ───────────────────────────────
    let hijri_label = gtk::Label::new(Some(""));
    hijri_label.add_css_class("hijri");
    hijri_label.set_halign(gtk::Align::Start);
    hijri_label.set_hexpand(true);
    hijri_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    card.append(&hijri_label);

    // ── Kotak countdown ──────────────────────────────────────────
    let cd_box = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    cd_box.add_css_class("countdown");
    let cd_icon = gtk::Image::new();
    cd_icon.set_pixel_size(28);
    cd_icon.set_halign(gtk::Align::Center);
    cd_icon.set_valign(gtk::Align::Center);
    cd_icon.set_size_request(30, 30);

    let cd_text = gtk::Box::new(gtk::Orientation::Vertical, 0);
    cd_text.set_hexpand(true);
    let cd_title = gtk::Label::new(Some("Menuju …"));
    cd_title.add_css_class("countdown-title");
    cd_title.set_halign(gtk::Align::Start);
    let cd_time = gtk::Label::new(Some("00:00:00"));
    cd_time.add_css_class("countdown-time");
    cd_time.set_halign(gtk::Align::Start);
    cd_text.append(&cd_title);
    cd_text.append(&cd_time);
    cd_box.append(&cd_icon);
    cd_box.append(&cd_text);
    card.append(&cd_box);

    // ── 8 baris jadwal dengan ikon SVG ───────────────────────────
    let mut rows = Vec::new();
    for name in ROW_NAMES {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 9);
        row.add_css_class("row");
        let icon = gtk::Image::new();
        icon.set_pixel_size(17);
        icon.set_valign(gtk::Align::Center);
        icon.set_size_request(19, 19);
        let name_label = gtk::Label::new(Some(name));
        name_label.add_css_class("row-name");
        name_label.set_halign(gtk::Align::Start);
        name_label.set_hexpand(true);
        let time_label = gtk::Label::new(Some("--:--"));
        time_label.add_css_class("row-time");
        time_label.set_halign(gtk::Align::End);
        row.append(&icon);
        row.append(&name_label);
        row.append(&time_label);
        card.append(&row);
        rows.push(RowWidgets {
            container: row,
            icon,
            name: name_label,
            time: time_label,
        });
    }

    // ── Kalender Hijriah + Masehi satu bulan ─────────────────────
    let cal_box = gtk::Box::new(gtk::Orientation::Vertical, 5);
    cal_box.add_css_class("calendar");
    let cal_title = gtk::Label::new(Some(""));
    cal_title.add_css_class("cal-title");
    cal_title.set_halign(gtk::Align::Start);
    cal_title.set_hexpand(true);
    let cal_sub = gtk::Label::new(Some(""));
    cal_sub.add_css_class("cal-sub");
    cal_sub.set_halign(gtk::Align::Start);
    cal_sub.set_hexpand(true);
    cal_sub.set_ellipsize(gtk::pango::EllipsizeMode::End);
    cal_box.append(&cal_title);
    cal_box.append(&cal_sub);

    let cal_grid = gtk::Grid::new();
    cal_grid.set_column_homogeneous(true);
    cal_grid.set_row_homogeneous(true);
    cal_grid.set_column_spacing(2);
    cal_grid.set_row_spacing(2);
    for (col, wd) in hijri::WEEKDAY_SHORT.iter().enumerate() {
        let l = gtk::Label::new(Some(wd));
        l.add_css_class("cal-weekday");
        l.set_halign(gtk::Align::Center);
        cal_grid.attach(&l, col as i32, 0, 1, 1);
    }
    let mut cal_cells = Vec::with_capacity(42);
    for idx in 0..42usize {
        let cell = gtk::Box::new(gtk::Orientation::Vertical, 0);
        cell.add_css_class("cal-cell");
        cell.set_halign(gtk::Align::Fill);
        cell.set_valign(gtk::Align::Fill);
        let greg = gtk::Label::new(Some(""));
        greg.add_css_class("cal-greg");
        greg.set_halign(gtk::Align::Center);
        let hij = gtk::Label::new(Some(""));
        hij.add_css_class("cal-hijri");
        hij.set_halign(gtk::Align::Center);
        let dot = gtk::Label::new(Some(" "));
        dot.add_css_class("cal-dot");
        dot.set_halign(gtk::Align::Center);
        cell.append(&greg);
        cell.append(&hij);
        cell.append(&dot);
        let col = (idx % 7) as i32;
        let row = (idx / 7 + 1) as i32;
        cal_grid.attach(&cell, col, row, 1, 1);
        cal_cells.push(CalCell {
            container: cell,
            greg,
            hijri: hij,
            dot,
        });
    }
    cal_box.append(&cal_grid);
    let cal_agenda = gtk::Box::new(gtk::Orientation::Vertical, 2);
    cal_agenda.add_css_class("cal-agenda");
    cal_box.append(&cal_agenda);
    card.append(&cal_box);

    // ── Menu klik kanan ──────────────────────────────────────────
    let act_settings = gio::SimpleAction::new("settings", None);
    {
        let shared = shared.clone();
        let app = app.clone();
        act_settings.connect_activate(move |_, _| {
            settings::open_settings(&app, &shared);
        });
    }
    window.add_action(&act_settings);

    let move_action = gio::SimpleAction::new_stateful("move-mode", None, &false.to_variant());
    {
        let shared = shared.clone();
        move_action.connect_activate(move |action, _| {
            let mut st = shared.borrow_mut();
            st.move_mode = !st.move_mode;
            let state = st.move_mode;
            action.set_state(&state.to_variant());
            if let Some(w) = &st.widget {
                if state {
                    w.card.add_css_class("move-mode");
                } else {
                    w.card.remove_css_class("move-mode");
                }
            }
        });
    }
    window.add_action(&move_action);

    let act_refresh = gio::SimpleAction::new("refresh-location", None);
    {
        let shared = shared.clone();
        act_refresh.connect_activate(move |_, _| {
            {
                let st = shared.borrow();
                if let Some(w) = &st.widget {
                    w.loc_label.set_label("Memperbarui lokasi…");
                }
            }
            spawn_location_fetch(&shared, true);
        });
    }
    window.add_action(&act_refresh);

    let act_check_update = gio::SimpleAction::new("check-update", None);
    {
        let shared = shared.clone();
        act_check_update.connect_activate(move |_, _| {
            spawn_update_check(&shared, true);
        });
    }
    window.add_action(&act_check_update);

    let act_reset = gio::SimpleAction::new("reset-position", None);
    {
        let shared = shared.clone();
        act_reset.connect_activate(move |_, _| {
            let mut st = shared.borrow_mut();
            st.pos_override = None;
            st.cfg.widget_x = None;
            st.cfg.widget_y = None;
            let _ = st.cfg.save();
            st.position_widget();
        });
    }
    window.add_action(&act_reset);

    let act_quit = gio::SimpleAction::new("quit", None);
    {
        let shared = shared.clone();
        let app = app.clone();
        act_quit.connect_activate(move |_, _| {
            quit_app(&app, &shared);
        });
    }
    window.add_action(&act_quit);

    let menu = gio::Menu::new();
    menu.append(Some("Pengaturan..."), Some("win.settings"));
    menu.append(Some("Mode Geser"), Some("win.move-mode"));
    menu.append(Some("Perbarui Lokasi"), Some("win.refresh-location"));
    menu.append(Some("Cek Update"), Some("win.check-update"));
    menu.append(Some("Reset Posisi"), Some("win.reset-position"));
    menu.append(Some("Keluar"), Some("win.quit"));

    let popover = gtk::PopoverMenu::from_model(Some(&menu));
    popover.set_parent(&card);
    popover.set_has_arrow(false);

    // Klik kanan (button 3) → popup menu di posisi pointer.
    let right_click = gtk::GestureClick::new();
    right_click.set_button(3);
    right_click.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let popover = popover.clone();
        right_click.connect_pressed(move |gesture, _n, x, y| {
            gesture.set_state(gtk::EventSequenceState::Claimed);
            popover.set_pointing_to(Some(&gtk::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
            popover.popup();
        });
    }
    card.add_controller(right_click);

    // Drag kiri: hanya aktif bila "Mode Geser" menyala atau Alt ditahan.
    let drag = gtk::GestureDrag::new();
    drag.set_button(1);
    {
        let shared = shared.clone();
        drag.connect_drag_begin(move |_g, _x, _y| {
            let mut st = shared.borrow_mut();
            let alt = platform::alt_pressed();
            let allowed = st.move_mode || alt;
            if !allowed {
                st.drag_active = false;
                return;
            }
            let Some(w) = &st.widget else {
                st.drag_active = false;
                return;
            };
            let Some(pos) = platform::window_position(&w.window) else {
                st.drag_active = false;
                return;
            };
            let ptr = platform::pointer().map(|(x, y, _)| (x, y));
            st.drag_origin = Some(pos);
            st.drag_pointer_start = ptr;
            st.drag_active = true;
            st.drag_moved = false;
        });
    }
    {
        let shared = shared.clone();
        drag.connect_drag_update(move |_g, _ox, _oy| {
            // Posisi pointer root lebih andal daripada offset lokal saat
            // jendela sendiri yang digeser.
            let Some((px, py, _)) = platform::pointer() else {
                return;
            };
            let mut st = shared.borrow_mut();
            if !st.drag_active {
                return;
            }
            let (Some((sx, sy)), Some((p0x, p0y))) = (st.drag_origin, st.drag_pointer_start)
            else {
                return;
            };
            let nx = sx + (px - p0x);
            let ny = sy + (py - p0y);
            if let Some(w) = &st.widget {
                if platform::move_window(&w.window, nx, ny).is_ok() {
                    st.drag_moved = true;
                }
            }
        });
    }
    {
        let shared = shared.clone();
        drag.connect_drag_end(move |_g, _ox, _oy| {
            let mut st = shared.borrow_mut();
            if !st.drag_active {
                return;
            }
            st.drag_active = false;
            st.drag_origin = None;
            st.drag_pointer_start = None;
            if !st.drag_moved {
                return;
            }
            if let Some(w) = &st.widget {
                if let Some((x, y)) = platform::window_position(&w.window) {
                    st.pos_override = Some((x, y));
                    st.cfg.widget_x = Some(x);
                    st.cfg.widget_y = Some(y);
                    let _ = st.cfg.save();
                }
            }
        });
    }
    card.add_controller(drag);

    // ── Simpan UI ke state, tampilkan, lalu jadwalkan operasi X11 ──
    // Selalu present() agar GtkApplication tetap hidup; refresh_ui segera
    // menyembunyikan kembali bila cfg.show_widget = false (sebelum frame
    // pertama digambar, jadi tidak berkedip).
    window.present();
    {
        let mut st = shared.borrow_mut();
        st.widget = Some(WidgetUi {
            window: window.clone(),
            card,
            title_label: title,
            loc_label,
            hijri_label,
            cd_box,
            cd_icon,
            cd_title,
            cd_time,
            rows,
            cal_box,
            cal_title,
            cal_sub,
            cal_cells,
            cal_agenda,
            move_action,
            popover,
        });
    }

    // Terapkan state X11 setelah window ter-map (beberapa kali untuk
    // memastikan window manager sudah menerima map request).
    let win_ref = window.clone();
    glib::timeout_add_local_once(Duration::from_millis(40), move || {
        platform::set_widget_states(&win_ref);
    });
    let win_ref = window.clone();
    let shared2 = shared.clone();
    glib::timeout_add_local_once(Duration::from_millis(180), move || {
        platform::set_widget_states(&win_ref);
        let mut st = shared2.borrow_mut();
        st.position_widget();
    });
    let win_ref = window.clone();
    let shared2 = shared.clone();
    glib::timeout_add_local_once(Duration::from_millis(650), move || {
        platform::set_widget_states(&win_ref);
        let mut st = shared2.borrow_mut();
        st.position_widget();
    });

    let shared_map = shared.clone();
    window.connect_map(move |win| {
        let win = win.clone();
        let shared = shared_map.clone();
        glib::timeout_add_local_once(Duration::from_millis(60), move || {
            platform::set_widget_states(&win);
            let mut st = shared.borrow_mut();
            st.position_widget();
        });
    });

    // Windows: GTK4 menghapus WS_EX_TOOLWINDOW saat memperbarui style bits,
    // jadi terapkan ulang segera setelah surface (HWND) dibuat, sebelum map.
    #[cfg(target_os = "windows")]
    {
        let win_realize = window.clone();
        window.connect_realize(move |_| {
            platform::set_widget_states(&win_realize);
        });
    }
}

/// Kirim notifikasi uji lalu keluar (dipakai saat hanya `--test-notification`
/// dan widget belum berjalan).
fn quit_app(app: &gtk::Application, shared: &Rc<RefCell<AppState>>) {
    {
        let st = shared.borrow();
        if let Some(w) = &st.widget {
            w.window.set_visible(false);
        }
        if let Some(su) = &st.settings_ui {
            su.window.set_visible(false);
        }
    }
    app.quit();
}

/// Jalankan fetch lokasi di thread terpisah; hasil dikirim lewat channel dan
/// diproses pada tick berikutnya. `force = true` melewati cache 1 jam.
pub fn spawn_location_fetch(shared: &Rc<RefCell<AppState>>, force: bool) {
    let tx = {
        let mut st = shared.borrow_mut();
        if st.loc_fetching {
            return;
        }
        st.loc_fetching = true;
        st.last_auto_fetch = Local::now().timestamp();
        st.loc_tx.clone()
    };
    std::thread::spawn(move || {
        let loc = location::get_location(force);
        let _ = tx.send(loc);
    });
}

/// Jalankan sinkronisasi hari libur & Google Calendar di thread terpisah.
pub fn spawn_events_fetch(shared: &Rc<RefCell<AppState>>, force: bool) {
    let (show_holidays, gcal_enabled, gcal_url, tx) = {
        let mut st = shared.borrow_mut();
        let gcal_on = st.cfg.gcal_enabled && !st.cfg.gcal_ics_url.trim().is_empty();
        if st.events_fetching {
            return;
        }
        if !force && !st.cfg.show_holidays && !gcal_on {
            return;
        }
        st.events_fetching = true;
        (
            st.cfg.show_holidays,
            gcal_on,
            st.cfg.gcal_ics_url.clone(),
            st.events_tx.clone(),
        )
    };
    std::thread::spawn(move || {
        let res = events::fetch_all(show_holidays, gcal_enabled, &gcal_url);
        let _ = tx.send(res);
    });
}

/// Format waktu sinkron untuk label status.
fn format_sync_time(ts: i64) -> String {
    use chrono::TimeZone;
    match Local.timestamp_opt(ts, 0).single() {
        Some(dt) => dt.format("%d/%m %H:%M").to_string(),
        None => "-".to_string(),
    }
}

/// Terapkan perubahan konfigurasi dari Pengaturan: sanitasi, simpan, hitung
/// ulang jadwal, live preview di widget, tulis status, dan reposisi bila perlu.
pub fn commit_settings(
    shared: &Rc<RefCell<AppState>>,
    change: SettingsChange,
    f: impl FnOnce(&mut AppState),
) {
    {
        let mut st = shared.borrow_mut();
        f(&mut st);
        if change.reset_override {
            st.pos_override = None;
            st.cfg.widget_x = None;
            st.cfg.widget_y = None;
        }
        st.cfg.sanitize();
        let _ = st.cfg.save();
        st.recompute();
        st.refresh_ui();
        st.last_status = None;
        st.write_status();
    }
    if change.reposition {
        for delay in [60u64, 220u64, 480u64] {
            let shared2 = shared.clone();
            glib::timeout_add_local_once(Duration::from_millis(delay), move || {
                let mut st = shared2.borrow_mut();
                st.position_widget();
            });
        }
    }
}

/// Mulai pengecekan rilis terbaru di thread latar. `manual = true` dipicu
/// tombol "Cek Update Sekarang" / menu widget sehingga selalu memberi notifikasi.
pub fn spawn_update_check(shared: &Rc<RefCell<AppState>>, manual: bool) {
    let tx = {
        let mut st = shared.borrow_mut();
        if st.update_checking || st.update_installing {
            if manual {
                let status = if st.update_installing {
                    "Update sedang diunduh & dipasang..."
                } else {
                    "Sedang memeriksa update ke GitHub..."
                }
                .to_string();
                st.update_status = status.clone();
                if let Some(su) = &st.settings_ui {
                    su.update_status.set_label(&status);
                }
            }
            return;
        }
        st.update_checking = true;
        if manual {
            let status = "Memeriksa update ke GitHub...".to_string();
            st.update_status = status.clone();
            if let Some(su) = &st.settings_ui {
                su.update_status.set_label(&status);
            }
        }
        st.update_tx.clone()
    };
    std::thread::spawn(move || {
        let result = update::fetch_latest();
        let _ = tx.send(update::UpdateMsg::Checked { manual, result });
    });
}

/// Unduh & siapkan update di thread latar (hasil dikirim lewat `update_tx`).
pub fn spawn_update_install(shared: &Rc<RefCell<AppState>>, info: update::ReleaseInfo) {
    let tx = shared.borrow().update_tx.clone();
    std::thread::spawn(move || {
        let result = update::download_and_stage(&info);
        let _ = tx.send(update::UpdateMsg::Installed { result });
    });
}

/// Tick utama (2× per detik): hasil fetch lokasi, pergantian hari, hitung
/// mundur, highlight, status JSON, notifikasi, dan auto-refresh lokasi per jam.
fn on_tick(shared: &Rc<RefCell<AppState>>) {
    let now = Local::now();
    let mut need_spawn_auto = false;
    let mut need_spawn_events = false;
    let mut need_spawn_update_check = false;
    let mut install_request: Option<update::ReleaseInfo> = None;
    let mut restart_request: Option<(update::RestartKind, gtk::Application)> = None;

    {
        let mut st = shared.borrow_mut();

        // 1) Hasil fetch lokasi dari thread.
        let mut got_location = false;
        while let Ok(loc) = st.loc_rx.try_recv() {
            st.loc_fetching = false;
            st.auto_location = loc;
            got_location = true;
        }
        let mut structural = got_location;
        if got_location {
            st.recompute();
        }

        // 1b) Hasil sinkronisasi hari libur / Google Calendar.
        let mut got_events = false;
        while let Ok(res) = st.events_rx.try_recv() {
            st.events_fetching = false;
            got_events = true;
            let mut holidays: Vec<Event> = st
                .events
                .iter()
                .filter(|e| e.source == EventSource::Holiday)
                .cloned()
                .collect();
            let gcal_on = st.cfg.gcal_enabled && !st.cfg.gcal_ics_url.trim().is_empty();
            let mut gcal: Vec<Event> = if gcal_on {
                st.events
                    .iter()
                    .filter(|e| e.source == EventSource::Gcal)
                    .cloned()
                    .collect()
            } else {
                Vec::new()
            };
            let mut errors: Vec<String> = Vec::new();
            if let Some(hr) = res.holiday {
                match hr {
                    Ok(v) => holidays = v,
                    Err(e) => errors.push(format!("Hari libur: {e}")),
                }
            }
            if let Some(gr) = res.gcal {
                match gr {
                    Ok(v) => gcal = v,
                    Err(e) => errors.push(format!("Google Calendar: {e}")),
                }
            }
            holidays.extend(gcal);
            holidays.sort_by(|a, b| a.date.cmp(&b.date).then(a.title.cmp(&b.title)));
            let holiday_count = holidays
                .iter()
                .filter(|e| e.source == EventSource::Holiday)
                .count();
            let gcal_count = holidays
                .iter()
                .filter(|e| e.source == EventSource::Gcal)
                .count();
            st.events = holidays;
            st.last_events_fetch = res.fetched_at;
            events::save_cache(res.fetched_at, &st.events);
            let note = if errors.is_empty() {
                format!(
                    "Tersinkron {} · {} hari libur · {} event Gmail",
                    format_sync_time(res.fetched_at),
                    holiday_count,
                    gcal_count
                )
            } else {
                format!(
                    "{} (data terakhir tetap dipakai)",
                    errors.join(" · ")
                )
            };
            st.events_status = note.clone();
            if let Some(su) = &st.settings_ui {
                su.events_note.set_label(&note);
            }
        }
        if got_events {
            structural = true;
        }

        // 1c) Hasil pengecekan / pemasangan update.
        while let Ok(msg) = st.update_rx.try_recv() {
            match msg {
                update::UpdateMsg::Checked { manual, result } => {
                    st.update_checking = false;
                    st.last_update_check = now.timestamp();
                    st.update_state.last_check = now.timestamp();
                    update::save_state(&st.update_state);
                    match result {
                        Ok(info) => {
                            let newer = update::is_newer(&info.version, update::CURRENT_VERSION);
                            if newer {
                                let status = format!(
                                    "Update tersedia: v{} (terpasang v{}).",
                                    info.version,
                                    update::CURRENT_VERSION
                                );
                                st.update_status = status.clone();
                                if let Some(su) = &st.settings_ui {
                                    su.update_status.set_label(&status);
                                }
                                let first_notice =
                                    st.update_state.notified_version != info.version;
                                if first_notice || manual {
                                    update::send_update_available(&info);
                                }
                                if first_notice {
                                    st.update_state.notified_version = info.version.clone();
                                    update::save_state(&st.update_state);
                                }
                                if st.cfg.auto_update
                                    && !st.update_installing
                                    && st.update_state.auto_attempted_version != info.version
                                {
                                    st.update_state.auto_attempted_version = info.version.clone();
                                    update::save_state(&st.update_state);
                                    let kind = update::detect_install_kind();
                                    if update::auto_update_supported(Some(&info)) {
                                        st.update_installing = true;
                                        let status = format!(
                                            "Mengunduh & memasang update v{} secara otomatis...",
                                            info.version
                                        );
                                        st.update_status = status.clone();
                                        if let Some(su) = &st.settings_ui {
                                            su.update_status.set_label(&status);
                                        }
                                        install_request = Some(info.clone());
                                    } else {
                                        let reason = match kind {
                                            update::InstallKind::Unsupported(r) => r,
                                            _ => "aset update otomatis tidak tersedia pada rilis ini"
                                                .to_string(),
                                        };
                                        let status = format!(
                                            "Update v{} tersedia, tetapi update otomatis tidak tersedia: {reason}.",
                                            info.version
                                        );
                                        st.update_status = status.clone();
                                        if let Some(su) = &st.settings_ui {
                                            su.update_status.set_label(&status);
                                        }
                                    }
                                }
                                st.update_info = Some(info);
                            } else {
                                st.update_info = Some(info);
                                let status = format!(
                                    "Versi v{} sudah terbaru.",
                                    update::CURRENT_VERSION
                                );
                                st.update_status = status.clone();
                                if let Some(su) = &st.settings_ui {
                                    su.update_status.set_label(&status);
                                }
                                if manual {
                                    update::send_up_to_date();
                                }
                            }
                        }
                        Err(e) => {
                            let status = format!("Gagal memeriksa update: {e}");
                            st.update_status = status.clone();
                            if let Some(su) = &st.settings_ui {
                                su.update_status.set_label(&status);
                            }
                            if manual {
                                notify::send("Cek update gagal", &e);
                            }
                        }
                    }
                }
                update::UpdateMsg::Installed { result } => {
                    st.update_installing = false;
                    match result {
                        Ok(staged) => {
                            let status = format!(
                                "Update v{} terpasang. Memulai ulang aplikasi...",
                                staged.version
                            );
                            st.update_status = status.clone();
                            if let Some(su) = &st.settings_ui {
                                su.update_status.set_label(&status);
                            }
                            update::send_update_installed(&staged.version);
                            restart_request = Some((staged.restart, st.app.clone()));
                        }
                        Err(e) => {
                            let status = format!("Update otomatis gagal: {e}");
                            st.update_status = status.clone();
                            if let Some(su) = &st.settings_ui {
                                su.update_status.set_label(&status);
                            }
                            update::send_update_failed(&e);
                        }
                    }
                }
            }
        }

        // 2) Pergantian hari.
        if st.date != now.date_naive() {
            st.recompute();
            structural = true;
        }

        // 3) Hitung mundur & sholat berikutnya.
        let new_next = st.times.next_prayer(local_hours(&now));
        let next_changed = new_next.name != st.next.name
            || (new_next.time_hours - st.next.time_hours).abs() > 1e-9;
        st.next = new_next;

        if structural || next_changed {
            st.refresh_ui();
        } else if let Some(w) = &st.widget {
            let text = hisab::format_countdown(st.next.remaining_secs);
            if w.cd_time.label().as_str() != text {
                w.cd_time.set_label(&text);
            }
        }

        // 4) Status JSON untuk top bar.
        st.write_status();

        // 5) Notifikasi pengingat & tepat waktu (dengan deduplikasi).
        {
            let AppState {
                cfg,
                times,
                notified,
                ..
            } = &mut *st;
            notify::check_and_fire(cfg, times, &now, notified);
        }

        // 6) Watchdog state desktop: pastikan widget tetap di dasar z-order &
        //    tidak muncul di taskbar (WM bisa melepasnya saat jendela aktif).
        //    Di Windows GTK4 dapat mereset WS_EX_TOOLWINDOW tiap style update,
        //    jadi pemeriksaan dilakukan tiap tick (500 ms) di sana.
        st.tick_count = st.tick_count.wrapping_add(1);
        let ensure_every = if cfg!(target_os = "windows") { 1 } else { 4 };
        if st.tick_count % ensure_every == 0 {
            if let Some(w) = &st.widget {
                if w.window.is_visible() {
                    platform::ensure_widget_states(&w.window);
                }
            }
        }

        // 7) Auto-refresh lokasi tiap jam (hanya mode Otomatis).
        if st.cfg.location_mode == LocationMode::Auto
            && !st.loc_fetching
            && now.timestamp() - st.last_auto_fetch >= 3600
        {
            need_spawn_auto = true;
        }

        // 8) Auto-refresh hari libur / Google Calendar tiap 6 jam.
        let gcal_on = st.cfg.gcal_enabled && !st.cfg.gcal_ics_url.trim().is_empty();
        if (st.cfg.show_holidays || gcal_on)
            && !st.events_fetching
            && now.timestamp() - st.last_events_fetch >= 6 * 3600
        {
            need_spawn_events = true;
        }

        // 9) Cek update aplikasi tiap 6 jam (bila diaktifkan).
        if st.cfg.check_updates
            && !st.update_checking
            && !st.update_installing
            && update::check_due(st.last_update_check)
        {
            need_spawn_update_check = true;
        }
    }

    if need_spawn_auto {
        spawn_location_fetch(shared, false);
    }
    if need_spawn_events {
        spawn_events_fetch(shared, false);
    }
    if need_spawn_update_check {
        spawn_update_check(shared, false);
    }
    if let Some(info) = install_request {
        spawn_update_install(shared, info);
    }
    if let Some((restart, app)) = restart_request {
        match update::spawn_restart(&restart) {
            Ok(()) => {
                glib::timeout_add_local_once(Duration::from_millis(350), move || {
                    app.quit();
                });
            }
            Err(e) => {
                let status = format!("Gagal memulai ulang aplikasi: {e}");
                let mut st = shared.borrow_mut();
                st.update_installing = false;
                st.update_status = status.clone();
                if let Some(su) = &st.settings_ui {
                    su.update_status.set_label(&status);
                }
            }
        }
    }
}

/// Buat state + widget bila belum ada, atau kembalikan yang sudah ada.
fn ensure_state(
    app: &gtk::Application,
    cell: &Rc<RefCell<Option<Rc<RefCell<AppState>>>>>,
) -> Rc<RefCell<AppState>> {
    if let Some(existing) = cell.borrow().as_ref() {
        return existing.clone();
    }

    let cfg = Config::load();
    let auto_location = location::cached_or_fallback();
    let (loc_tx, loc_rx) = mpsc::channel();
    let (events_tx, events_rx) = mpsc::channel();
    let (update_tx, update_rx) = mpsc::channel();
    let now = Local::now();
    let update_state = update::load_state();
    let last_update_check = update_state.last_check;
    let today = now.date_naive().format("%Y-%m-%d").to_string();
    let notified = NotifiedStore::load_for(&today);
    let (cached_events, events_fetched_at) = events::load_cache();
    let events = if cached_events.is_empty() {
        events::bundled_holidays()
    } else {
        cached_events
    };
    let events_status = if events_fetched_at > 0 {
        "Memuat cache kalender…".to_string()
    } else {
        "Hari libur bawaan (offline)".to_string()
    };

    let css_provider = gtk::CssProvider::new();
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &css_provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let initial_loc = match cfg.location_mode {
        LocationMode::Auto => auto_location.clone(),
        LocationMode::Manual => Location::manual(
            &cfg.manual_location.name,
            cfg.manual_location.lat,
            cfg.manual_location.lon,
            cfg.manual_location.elevation_m,
        ),
    };
    let opts = HisabOptions {
        ashar_method: cfg.ashar_method,
        subuh_angle: cfg.subuh_angle,
        isya_angle: cfg.isya_angle,
        offsets_hours: cfg.offsets.to_hours(),
    };
    let times = PrayerTimes::compute_with(
        now.date_naive(),
        initial_loc.lat,
        initial_loc.lon,
        initial_loc.elevation_m,
        Location::timezone_offset_hours(),
        &opts,
    );
    let next = times.next_prayer(local_hours(&now));
    let saved_pos = match (cfg.widget_x, cfg.widget_y) {
        (Some(x), Some(y)) => Some((x, y)),
        _ => None,
    };

    let state = AppState {
        cfg,
        auto_location,
        location: initial_loc,
        times,
        date: now.date_naive(),
        next,
        move_mode: false,
        pos_override: saved_pos,
        widget: None,
        settings_ui: None,
        loc_tx,
        loc_rx,
        loc_fetching: false,
        last_auto_fetch: now.timestamp(),
        last_status: None,
        events,
        events_status,
        events_tx,
        events_rx,
        events_fetching: false,
        last_events_fetch: events_fetched_at,
        notified,
        css_provider,
        app: app.clone(),
        update_tx,
        update_rx,
        update_checking: false,
        update_installing: false,
        update_status: "Belum memeriksa update.".to_string(),
        update_info: None,
        update_state,
        last_update_check,
        drag_origin: None,
        drag_pointer_start: None,
        drag_active: false,
        drag_moved: false,
        tick_count: 0,
    };
    let shared = Rc::new(RefCell::new(state));
    *cell.borrow_mut() = Some(shared.clone());

    build_widget(app, &shared);
    {
        let mut st = shared.borrow_mut();
        st.refresh_ui();
        st.write_status();
    }

    // Fetch lokasi otomatis (pakai cache bila masih segar) di background.
    if shared.borrow().cfg.location_mode == LocationMode::Auto {
        spawn_location_fetch(&shared, false);
    }

    // Sinkronkan hari libur / Google Calendar di background (tanpa blokir UI).
    {
        let st = shared.borrow();
        let gcal_on = st.cfg.gcal_enabled && !st.cfg.gcal_ics_url.trim().is_empty();
        if st.cfg.show_holidays || gcal_on {
            drop(st);
            spawn_events_fetch(&shared, false);
        }
    }

    let shared_tick = shared.clone();
    glib::timeout_add_local(Duration::from_millis(500), move || {
        on_tick(&shared_tick);
        glib::ControlFlow::Continue
    });

    shared
}

/// Titik masuk semua invokasi (lokal maupun remote via D-Bus).
fn dispatch(
    app: &gtk::Application,
    args: &[String],
    cell: &Rc<RefCell<Option<Rc<RefCell<AppState>>>>>,
) -> i32 {
    let want_settings = args.iter().any(|a| a == "--settings" || a == "-s");
    let want_test = args
        .iter()
        .any(|a| a == "--test-notification" || a == "--test-notify");
    let want_refresh = args
        .iter()
        .any(|a| a == "--refresh-location" || a == "--refresh");

    if want_test && cell.borrow().is_none() {
        // Hanya minta notifikasi uji dan widget belum berjalan: kirim lalu keluar.
        notify::send_test();
        let app2 = app.clone();
        glib::timeout_add_local_once(Duration::from_millis(120), move || {
            app2.quit();
        });
        return 0;
    }

    let shared = ensure_state(app, cell);

    if want_test {
        notify::send_test();
    }

    if want_refresh {
        {
            let st = shared.borrow();
            if let Some(w) = &st.widget {
                w.loc_label.set_label("Memperbarui lokasi…");
            }
        }
        spawn_location_fetch(&shared, true);
    }

    if want_settings {
        settings::open_settings(app, &shared);
    } else if !want_test && !want_refresh {
        // Invokasi tanpa argumen: pastikan widget terlihat, kecuali pengguna
        // mematikan opsi "Tampilkan widget di desktop".
        let st = shared.borrow();
        if st.cfg.show_widget {
            if let Some(w) = &st.widget {
                if !w.window.is_visible() {
                    w.window.present();
                }
            }
        }
    }
    0
}

fn main() -> glib::ExitCode {
    // `--version` / `-V`: berguna untuk installer & pengecekan cepat tanpa GUI.
    if std::env::args().skip(1).any(|a| a == "--version" || a == "-V") {
        println!("muslim-widget {}", env!("CARGO_PKG_VERSION"));
        return glib::ExitCode::SUCCESS;
    }

    // Di Linux, utamakan backend X11 (termasuk lewat XWayland) agar posisi
    // widget, drag, dan state desktop bekerja sama seperti sebelumnya.
    #[cfg(target_os = "linux")]
    if std::env::var_os("GDK_BACKEND").is_none() && std::env::var_os("DISPLAY").is_some() {
        std::env::set_var("GDK_BACKEND", "x11");
    }

    glib::set_application_name("Muslim Widget");
    glib::set_prgname(Some("muslim-widget"));

    #[cfg(target_os = "macos")]
    {
        // Identitas bundle untuk pusat notifikasi macOS.
        let _ = notify_rust::set_application("com.muslimwidget.desktop");
    }

    let app = gtk::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();

    let cell: Rc<RefCell<Option<Rc<RefCell<AppState>>>>> = Rc::new(RefCell::new(None));

    {
        let cell = cell.clone();
        app.connect_command_line(move |app, cmd| {
            let args: Vec<String> = cmd
                .arguments()
                .into_iter()
                .skip(1)
                .map(|s| s.to_string_lossy().to_string())
                .collect();
            dispatch(app, &args, &cell)
        });
    }
    {
        let cell = cell.clone();
        app.connect_activate(move |app| {
            dispatch(app, &[], &cell);
        });
    }

    app.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widget_positions_cover_all_seven_presets() {
        let wa = platform::WorkArea {
            x: 0,
            y: 30,
            w: 1920,
            h: 1050,
        };
        let (ww, wh) = (304, 708);
        let cases = [
            (WidgetPosition::TopRight, (1592, 54)),
            (WidgetPosition::TopLeft, (24, 54)),
            (WidgetPosition::MiddleRight, (1592, 30 + (1050 - 708) / 2)),
            (WidgetPosition::Center, ((1920 - 304) / 2, 30 + (1050 - 708) / 2)),
            (WidgetPosition::MiddleLeft, (24, 30 + (1050 - 708) / 2)),
            (WidgetPosition::BottomRight, (1592, 30 + 1050 - 708 - 24)),
            (WidgetPosition::BottomLeft, (24, 30 + 1050 - 708 - 24)),
        ];
        for (pos, expected) in cases {
            assert_eq!(
                compute_widget_position(pos, wa, ww, wh, 24, 24),
                expected,
                "posisi {pos:?}"
            );
        }
    }

    #[test]
    fn widget_positions_never_negative_when_window_larger_than_workarea() {
        let wa = platform::WorkArea {
            x: 0,
            y: 30,
            w: 300,
            h: 400,
        };
        assert_eq!(
            compute_widget_position(WidgetPosition::Center, wa, 320, 440, 24, 24),
            (0, 30)
        );
    }
}
