//! Jendela Pengaturan dengan live preview ke widget wallpaper.
//!
//! Semua kontrol langsung memanggil `commit_settings` sehingga perubahan
//! tersimpan ke `~/.config/sholat-widget/config.json`, jadwal dihitung ulang,
//! dan widget di wallpaper langsung berubah tanpa menekan tombol Simpan.

#![allow(deprecated)] // GtkColorButton masih tersedia & berfungsi di GTK 4.14

use crate::config::{AsharMethod, LocationMode, TimeSeparator, WidgetPosition};
use crate::theme;
use crate::{commit_settings, spawn_location_fetch, AppState, SettingsChange};
use gtk::gio::prelude::*;
use gtk::prelude::*;
use gtk4 as gtk;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Duration;

const ROW_NAMES: [&str; 8] = [
    "Imsak", "Subuh", "Terbit", "Syuruq", "Dzuhur", "Ashar", "Maghrib", "Isya",
];

/// Semua handle kontrol di jendela Pengaturan.
pub struct SettingsUi {
    pub window: gtk::ApplicationWindow,
    syncing: Rc<Cell<bool>>,
    ashar_drop: gtk::DropDown,
    offsets: Vec<gtk::SpinButton>,
    subuh_angle: gtk::SpinButton,
    isya_angle: gtk::SpinButton,
    loc_mode: gtk::DropDown,
    manual_box: gtk::Box,
    manual_name: gtk::Entry,
    manual_lat: gtk::SpinButton,
    manual_lon: gtk::SpinButton,
    manual_elev: gtk::SpinButton,
    auto_note: gtk::Label,
    notify_before: gtk::Switch,
    notify_before_min: gtk::SpinButton,
    notify_at: gtk::Switch,
    opacity: gtk::Scale,
    opacity_val: gtk::Label,
    bg_btn: gtk::ColorButton,
    text_btn: gtk::ColorButton,
    accent_btn: gtk::ColorButton,
    radius: gtk::Scale,
    radius_val: gtk::Label,
    padding: gtk::Scale,
    padding_val: gtk::Label,
    font_scale: gtk::Scale,
    font_scale_val: gtk::Label,
    position: gtk::DropDown,
    margin_x: gtk::SpinButton,
    margin_y: gtk::SpinButton,
    separator: gtk::DropDown,
    show_widget: gtk::Switch,
    show_imsak: gtk::Switch,
    show_terbit: gtk::Switch,
    show_syuruq: gtk::Switch,
}

/// Buka jendela Pengaturan (atau tampilkan kembali bila sudah pernah dibuat).
pub fn open_settings(app: &gtk::Application, shared: &Rc<RefCell<AppState>>) {
    if let Some(ui) = shared.borrow().settings_ui.clone() {
        sync_all(shared, &ui);
        ui.window.present();
        return;
    }

    let ui = build_settings(app, shared);
    shared.borrow_mut().settings_ui = Some(ui.clone());
    sync_all(shared, &ui);
    ui.window.present();
}

/// Terapkan perubahan config; diabaikan saat sedang sinkronisasi programatik.
fn apply(
    shared: &Rc<RefCell<AppState>>,
    syncing: &Rc<Cell<bool>>,
    change: SettingsChange,
    f: impl FnOnce(&mut AppState),
) {
    if syncing.get() {
        return;
    }
    commit_settings(shared, change, f);
}

/// Sinkronkan semua kontrol dari config terkini (dipakai saat membuka ulang
/// jendela dan setelah tombol Reset).
pub fn sync_all(shared: &Rc<RefCell<AppState>>, ui: &SettingsUi) {
    let (cfg, auto_label) = {
        let st = shared.borrow();
        (st.cfg.clone(), st.auto_location.label.clone())
    };

    ui.syncing.set(true);

    ui.ashar_drop.set_selected(cfg.ashar_method.index());
    for (i, spin) in ui.offsets.iter().enumerate() {
        spin.set_value(cfg.offsets.get(i) as f64);
    }
    ui.subuh_angle.set_value(cfg.subuh_angle);
    ui.isya_angle.set_value(cfg.isya_angle);

    ui.loc_mode.set_selected(cfg.location_mode.index());
    ui.manual_name.set_text(&cfg.manual_location.name);
    ui.manual_lat.set_value(cfg.manual_location.lat);
    ui.manual_lon.set_value(cfg.manual_location.lon);
    ui.manual_elev.set_value(cfg.manual_location.elevation_m);
    ui.manual_box
        .set_visible(cfg.location_mode == LocationMode::Manual);
    ui.auto_note
        .set_label(&format!("Lokasi otomatis saat ini: {auto_label}"));

    ui.notify_before.set_active(cfg.notify_before_enabled);
    ui.notify_before_min
        .set_value(cfg.notify_before_minutes as f64);
    ui.notify_before_min
        .set_sensitive(cfg.notify_before_enabled);
    ui.notify_at.set_active(cfg.notify_at_time);

    let opacity_pct = (cfg.opacity * 100.0).round();
    ui.opacity.set_value(opacity_pct);
    ui.opacity_val.set_label(&format!("{opacity_pct:.0}%"));
    ui.bg_btn.set_rgba(&theme::gdk_rgba(&cfg.bg_color, 1.0));
    ui.text_btn.set_rgba(&theme::gdk_rgba(&cfg.text_color, 1.0));
    ui.accent_btn
        .set_rgba(&theme::gdk_rgba(&cfg.accent_color, 1.0));

    ui.radius.set_value(cfg.border_radius);
    ui.radius_val.set_label(&format!("{:.0}px", cfg.border_radius));
    ui.padding.set_value(cfg.padding);
    ui.padding_val.set_label(&format!("{:.0}px", cfg.padding));
    let font_pct = (cfg.font_scale * 100.0).round();
    ui.font_scale.set_value(font_pct);
    ui.font_scale_val.set_label(&format!("{font_pct:.0}%"));

    ui.position.set_selected(cfg.position.index());
    ui.margin_x.set_value(cfg.margin_x as f64);
    ui.margin_y.set_value(cfg.margin_y as f64);
    ui.separator.set_selected(cfg.time_separator.index());
    ui.show_widget.set_active(cfg.show_widget);
    ui.show_imsak.set_active(cfg.show_imsak);
    ui.show_terbit.set_active(cfg.show_terbit);
    ui.show_syuruq.set_active(cfg.show_syuruq);

    ui.syncing.set(false);
}

// ── Helper pembuat widget ─────────────────────────────────────────

fn section(title: &str, desc: &str) -> (gtk::Box, gtk::Box) {
    let sec = gtk::Box::new(gtk::Orientation::Vertical, 9);
    sec.add_css_class("section");
    let t = gtk::Label::new(Some(title));
    t.add_css_class("section-title");
    t.set_halign(gtk::Align::Start);
    sec.append(&t);
    if !desc.is_empty() {
        let d = gtk::Label::new(Some(desc));
        d.add_css_class("section-desc");
        d.set_halign(gtk::Align::Start);
        d.set_wrap(true);
        d.set_xalign(0.0);
        d.set_max_width_chars(64);
        sec.append(&d);
    }
    let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    sec.append(&body);
    (sec, body)
}

fn field_row(label: &str, control: &impl IsA<gtk::Widget>) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let l = gtk::Label::new(Some(label));
    l.add_css_class("field-label");
    l.set_halign(gtk::Align::Start);
    l.set_valign(gtk::Align::Center);
    l.set_hexpand(true);
    l.set_xalign(0.0);
    row.append(&l);
    control.set_valign(gtk::Align::Center);
    row.append(control);
    row
}

fn small_label(text: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.add_css_class(class);
    l.set_halign(gtk::Align::Start);
    l.set_xalign(0.0);
    l.set_wrap(true);
    l.set_max_width_chars(64);
    l
}

fn make_switch(active: bool) -> gtk::Switch {
    let sw = gtk::Switch::new();
    sw.set_active(active);
    sw.set_valign(gtk::Align::Center);
    sw.set_halign(gtk::Align::End);
    sw
}

fn make_spin(min: f64, max: f64, step: f64, digits: u32, width_chars: i32) -> gtk::SpinButton {
    let sp = gtk::SpinButton::with_range(min, max, step);
    sp.set_numeric(true);
    sp.set_digits(digits);
    sp.set_width_chars(width_chars);
    sp.set_valign(gtk::Align::Center);
    sp
}

fn make_scale(min: f64, max: f64, step: f64) -> gtk::Scale {
    let sc = gtk::Scale::with_range(gtk::Orientation::Horizontal, min, max, step);
    sc.set_draw_value(false);
    sc.set_hexpand(true);
    sc.set_size_request(190, -1);
    sc.set_valign(gtk::Align::Center);
    sc
}

fn make_color_button(initial: &str, title: &str) -> gtk::ColorButton {
    let btn = gtk::ColorButton::with_rgba(&theme::gdk_rgba(initial, 1.0));
    btn.set_use_alpha(false);
    btn.set_title(title);
    btn.set_valign(gtk::Align::Center);
    btn
}

fn slider_row(
    label: &str,
    min: f64,
    max: f64,
    step: f64,
    initial: f64,
    value_text: &str,
) -> (gtk::Box, gtk::Scale, gtk::Label) {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let l = gtk::Label::new(Some(label));
    l.add_css_class("field-label");
    l.set_halign(gtk::Align::Start);
    l.set_valign(gtk::Align::Center);
    l.set_hexpand(true);
    l.set_xalign(0.0);
    let scale = make_scale(min, max, step);
    scale.set_value(initial);
    let val = gtk::Label::new(Some(value_text));
    val.add_css_class("value-suffix");
    val.set_valign(gtk::Align::Center);
    val.set_width_chars(5);
    val.set_xalign(1.0);
    row.append(&l);
    row.append(&scale);
    row.append(&val);
    (row, scale, val)
}

// ── Pembangun jendela ─────────────────────────────────────────────

fn build_settings(app: &gtk::Application, shared: &Rc<RefCell<AppState>>) -> Rc<SettingsUi> {
    let cfg = shared.borrow().cfg.clone();
    let syncing = Rc::new(Cell::new(false));

    // Weak reference ke SettingsUi untuk callback yang butuh sync ulang.
    let ui_slot: Rc<RefCell<Option<Weak<SettingsUi>>>> = Rc::new(RefCell::new(None));

    let window = gtk::ApplicationWindow::new(app);
    window.set_title(Some("Pengaturan — Jadwal Sholat"));
    window.set_default_size(520, 800);
    window.set_resizable(true);
    window.set_hide_on_close(true);

    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scrolled.set_hexpand(true);
    scrolled.set_vexpand(true);

    let root = gtk::Box::new(gtk::Orientation::Vertical, 14);
    root.add_css_class("settings-root");
    scrolled.set_child(Some(&root));
    window.set_child(Some(&scrolled));

    // ── Judul jendela ────────────────────────────────────────────
    let heading = gtk::Label::new(Some("Pengaturan Jadwal Sholat"));
    heading.add_css_class("settings-heading");
    heading.set_halign(gtk::Align::Start);
    root.append(&heading);
    let sub = gtk::Label::new(Some(
        "Perubahan langsung diterapkan (live preview) dan otomatis tersimpan. Metode default: Kemenag RI.",
    ));
    sub.add_css_class("settings-subheading");
    sub.set_halign(gtk::Align::Start);
    sub.set_xalign(0.0);
    sub.set_wrap(true);
    sub.set_max_width_chars(64);
    root.append(&sub);

    // ══════════════════════════════════════════════════════════════
    // 1. Metode & Koreksi
    // ══════════════════════════════════════════════════════════════
    let (sec_metode, body_metode) = section(
        "Metode & Koreksi",
        "Default Kemenag RI: Subuh -20°, Isya -18°, Ashar Syafi'i, ihtiyat ±2 menit, Imsak 10 menit sebelum Subuh, Syuruq 15 menit setelah Terbit.",
    );

    let ashar_drop = gtk::DropDown::from_strings(&AsharMethod::LABELS);
    ashar_drop.set_selected(cfg.ashar_method.index());
    ashar_drop.set_valign(gtk::Align::Center);
    body_metode.append(&field_row("Mazhab / Koreksi Ashar", &ashar_drop));
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        ashar_drop.connect_selected_notify(move |dd| {
            let idx = dd.selected();
            apply(&shared, &syncing, SettingsChange::NONE, |st| {
                st.cfg.ashar_method = AsharMethod::from_index(idx);
            });
        });
    }

    body_metode.append(&small_label(
        "Koreksi menit manual per waktu (-15 s.d. +15 menit)",
        "section-desc",
    ));

    let mut offsets: Vec<gtk::SpinButton> = Vec::new();
    for (i, name) in ROW_NAMES.iter().enumerate() {
        let spin = make_spin(-15.0, 15.0, 1.0, 0, 5);
        spin.set_value(cfg.offsets.get(i) as f64);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let l = gtk::Label::new(Some(&format!("{name} (menit)")));
        l.add_css_class("offset-label");
        l.set_halign(gtk::Align::Start);
        l.set_hexpand(true);
        l.set_xalign(0.0);
        row.append(&l);
        row.append(&spin);
        body_metode.append(&row);
        {
            let shared = shared.clone();
            let syncing = syncing.clone();
            spin.connect_value_changed(move |s| {
                let v = (s.value().round() as i32).clamp(-15, 15);
                apply(&shared, &syncing, SettingsChange::NONE, |st| {
                    st.cfg.offsets.set(i, v);
                });
            });
        }
        offsets.push(spin);
    }
    body_metode.append(&small_label(
        "Syuruq = saat matahari sudah terbit penuh, dihitung 15 menit setelah Terbit (default). Offset Syuruq bisa disesuaikan di atas.",
        "hint",
    ));

    let subuh_angle = make_spin(-30.0, -5.0, 0.5, 1, 6);
    subuh_angle.set_value(cfg.subuh_angle);
    body_metode.append(&field_row("Sudut Subuh (°)", &subuh_angle));
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        subuh_angle.connect_value_changed(move |s| {
            let v = s.value();
            apply(&shared, &syncing, SettingsChange::NONE, |st| {
                st.cfg.subuh_angle = v;
            });
        });
    }

    let isya_angle = make_spin(-30.0, -5.0, 0.5, 1, 6);
    isya_angle.set_value(cfg.isya_angle);
    body_metode.append(&field_row("Sudut Isya (°)", &isya_angle));
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        isya_angle.connect_value_changed(move |s| {
            let v = s.value();
            apply(&shared, &syncing, SettingsChange::NONE, |st| {
                st.cfg.isya_angle = v;
            });
        });
    }
    body_metode.append(&small_label(
        "Koreksi lanjutan opsional. Sudut negatif berarti di bawah ufuk; default Kemenag RI: Subuh -20.0°, Isya -18.0°.",
        "hint",
    ));

    let reset_btn = gtk::Button::with_label("Reset ke Default Kemenag RI");
    reset_btn.add_css_class("accent-button");
    reset_btn.set_halign(gtk::Align::Start);
    reset_btn.set_margin_top(2);
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        let ui_slot = ui_slot.clone();
        reset_btn.connect_clicked(move |_| {
            if syncing.get() {
                return;
            }
            {
                let mut st = shared.borrow_mut();
                st.cfg.reset_kemenag_defaults();
                st.cfg.sanitize();
                let _ = st.cfg.save();
                st.pos_override = None;
                st.recompute();
                st.refresh_ui();
                st.last_status = None;
                st.write_status();
            }
            if let Some(ui) = ui_slot.borrow().as_ref().and_then(|w| w.upgrade()) {
                sync_all(&shared, &ui);
            }
            refresh_auto_location(&shared);
            schedule_reposition(&shared);
        });
    }
    body_metode.append(&reset_btn);
    body_metode.append(&small_label(
        "Reset mengembalikan metode, offset, sudut, dan lokasi ke default Kemenag RI. Tampilan & notifikasi tidak diubah.",
        "hint",
    ));
    root.append(&sec_metode);

    // ══════════════════════════════════════════════════════════════
    // 2. Lokasi
    // ══════════════════════════════════════════════════════════════
    let (sec_lokasi, body_lokasi) = section(
        "Lokasi",
        "Pilih deteksi otomatis via IP Geolocation (ip-api.com, cache 1 jam) atau isi koordinat manual.",
    );

    let loc_mode = gtk::DropDown::from_strings(&LocationMode::LABELS);
    loc_mode.set_selected(cfg.location_mode.index());
    loc_mode.set_valign(gtk::Align::Center);
    body_lokasi.append(&field_row("Sumber lokasi", &loc_mode));

    let auto_note = small_label(
        &format!(
            "Lokasi otomatis saat ini: {}",
            shared.borrow().auto_location.label
        ),
        "hint",
    );
    body_lokasi.append(&auto_note);

    let manual_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    manual_box.set_visible(cfg.location_mode == LocationMode::Manual);

    let manual_name = gtk::Entry::new();
    manual_name.set_text(&cfg.manual_location.name);
    manual_name.set_placeholder_text(Some("contoh: Palembang"));
    manual_name.set_width_chars(22);
    manual_name.set_max_length(64);
    manual_name.set_valign(gtk::Align::Center);
    manual_box.append(&field_row("Nama Lokasi", &manual_name));
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        manual_name.connect_changed(move |e| {
            let text = e.text().to_string();
            apply(&shared, &syncing, SettingsChange::NONE, |st| {
                st.cfg.manual_location.name = text;
            });
        });
    }

    let manual_lat = make_spin(-90.0, 90.0, 0.01, 4, 10);
    manual_lat.set_value(cfg.manual_location.lat);
    manual_box.append(&field_row("Lintang / Latitude (°)", &manual_lat));
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        manual_lat.connect_value_changed(move |s| {
            let v = s.value();
            apply(&shared, &syncing, SettingsChange::NONE, |st| {
                st.cfg.manual_location.lat = v;
            });
        });
    }

    let manual_lon = make_spin(-180.0, 180.0, 0.01, 4, 10);
    manual_lon.set_value(cfg.manual_location.lon);
    manual_box.append(&field_row("Bujur / Longitude (°)", &manual_lon));
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        manual_lon.connect_value_changed(move |s| {
            let v = s.value();
            apply(&shared, &syncing, SettingsChange::NONE, |st| {
                st.cfg.manual_location.lon = v;
            });
        });
    }

    let manual_elev = make_spin(-500.0, 5000.0, 10.0, 0, 8);
    manual_elev.set_value(cfg.manual_location.elevation_m);
    manual_box.append(&field_row("Elevasi (meter)", &manual_elev));
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        manual_elev.connect_value_changed(move |s| {
            let v = s.value();
            apply(&shared, &syncing, SettingsChange::NONE, |st| {
                st.cfg.manual_location.elevation_m = v;
            });
        });
    }
    body_lokasi.append(&manual_box);
    body_lokasi.append(&small_label(
        "Elevasi memengaruhi koreksi dip 0.0347 × √elevasi (meter) untuk Terbit & Maghrib.",
        "hint",
    ));

    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        let manual_box = manual_box.clone();
        loc_mode.connect_selected_notify(move |dd| {
            let mode = LocationMode::from_index(dd.selected());
            manual_box.set_visible(mode == LocationMode::Manual);
            apply(&shared, &syncing, SettingsChange::NONE, |st| {
                st.cfg.location_mode = mode;
            });
            if mode == LocationMode::Auto {
                refresh_auto_location(&shared);
            }
        });
    }
    root.append(&sec_lokasi);

    // ══════════════════════════════════════════════════════════════
    // 3. Notifikasi
    // ══════════════════════════════════════════════════════════════
    let (sec_notif, body_notif) = section(
        "Notifikasi",
        "Notifikasi desktop untuk sholat wajib (Subuh, Dzuhur, Ashar, Maghrib, Isya). Setiap notifikasi hanya dikirim sekali per waktu.",
    );

    let notify_before = make_switch(cfg.notify_before_enabled);
    body_notif.append(&field_row(
        "Aktifkan pengingat sebelum adzan",
        &notify_before,
    ));
    let notify_before_min = make_spin(1.0, 120.0, 1.0, 0, 5);
    notify_before_min.set_value(cfg.notify_before_minutes as f64);
    notify_before_min.set_sensitive(cfg.notify_before_enabled);
    body_notif.append(&field_row(
        "Menit pengingat sebelum adzan",
        &notify_before_min,
    ));
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        let spin = notify_before_min.clone();
        notify_before.connect_active_notify(move |sw| {
            let on = sw.is_active();
            spin.set_sensitive(on);
            apply(&shared, &syncing, SettingsChange::NONE, |st| {
                st.cfg.notify_before_enabled = on;
            });
        });
    }
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        notify_before_min.connect_value_changed(move |s| {
            let v = (s.value().round() as i64).clamp(1, 120);
            apply(&shared, &syncing, SettingsChange::NONE, |st| {
                st.cfg.notify_before_minutes = v;
            });
        });
    }

    let notify_at = make_switch(cfg.notify_at_time);
    body_notif.append(&field_row(
        "Notifikasi tepat waktu sholat",
        &notify_at,
    ));
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        notify_at.connect_active_notify(move |sw| {
            let on = sw.is_active();
            apply(&shared, &syncing, SettingsChange::NONE, |st| {
                st.cfg.notify_at_time = on;
            });
        });
    }

    let test_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let test_btn = gtk::Button::with_label("Kirim Notifikasi Uji");
    let test_note = gtk::Label::new(Some(""));
    test_note.add_css_class("hint");
    test_note.set_halign(gtk::Align::Start);
    test_note.set_hexpand(true);
    test_note.set_wrap(true);
    test_note.set_xalign(0.0);
    test_row.append(&test_btn);
    test_row.append(&test_note);
    body_notif.append(&test_row);
    {
        let note = test_note.clone();
        test_btn.connect_clicked(move |_| {
            if crate::notify::send_test() {
                note.set_label("Terkirim — cek notifikasi di pojok layar.");
            } else {
                note.set_label("Gagal mengirim. Pastikan layanan notifikasi desktop aktif.");
            }
        });
    }
    root.append(&sec_notif);

    // ══════════════════════════════════════════════════════════════
    // 4. Tampilan & Gaya
    // ══════════════════════════════════════════════════════════════
    let (sec_tampilan, body_tampilan) = section(
        "Tampilan & Gaya",
        "Kustomisasi kartu widget di wallpaper. Perubahan langsung terlihat (live preview).",
    );

    let opacity_pct = (cfg.opacity * 100.0).round();
    let (row, opacity, opacity_val) = slider_row(
        "Transparansi background",
        0.0,
        100.0,
        1.0,
        opacity_pct,
        &format!("{opacity_pct:.0}%"),
    );
    body_tampilan.append(&row);
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        let val = opacity_val.clone();
        opacity.connect_value_changed(move |s| {
            if syncing.get() {
                return;
            }
            let p = s.value().round();
            val.set_label(&format!("{p:.0}%"));
            commit_settings(&shared, SettingsChange::RELAYOUT, |st| {
                st.cfg.opacity = p / 100.0;
            });
        });
    }

    let bg_btn = make_color_button(&cfg.bg_color, "Warna background");
    body_tampilan.append(&field_row("Warna background", &bg_btn));
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        bg_btn.connect_color_set(move |btn| {
            let hex = theme::hex_from_gdk(&btn.rgba());
            apply(&shared, &syncing, SettingsChange::RELAYOUT, |st| {
                st.cfg.bg_color = hex;
            });
        });
    }

    let text_btn = make_color_button(&cfg.text_color, "Warna teks utama");
    body_tampilan.append(&field_row("Warna teks utama", &text_btn));
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        text_btn.connect_color_set(move |btn| {
            let hex = theme::hex_from_gdk(&btn.rgba());
            apply(&shared, &syncing, SettingsChange::RELAYOUT, |st| {
                st.cfg.text_color = hex;
            });
        });
    }

    let accent_btn = make_color_button(&cfg.accent_color, "Warna aksen / highlight");
    body_tampilan.append(&field_row("Warna aksen / highlight", &accent_btn));
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        accent_btn.connect_color_set(move |btn| {
            let hex = theme::hex_from_gdk(&btn.rgba());
            apply(&shared, &syncing, SettingsChange::RELAYOUT, |st| {
                st.cfg.accent_color = hex;
            });
        });
    }

    let (row, radius, radius_val) = slider_row(
        "Border radius",
        0.0,
        40.0,
        1.0,
        cfg.border_radius,
        &format!("{:.0}px", cfg.border_radius),
    );
    body_tampilan.append(&row);
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        let val = radius_val.clone();
        radius.connect_value_changed(move |s| {
            if syncing.get() {
                return;
            }
            let v = s.value().round();
            val.set_label(&format!("{v:.0}px"));
            commit_settings(&shared, SettingsChange::RELAYOUT, |st| {
                st.cfg.border_radius = v;
            });
        });
    }

    let (row, padding, padding_val) = slider_row(
        "Padding",
        4.0,
        32.0,
        1.0,
        cfg.padding,
        &format!("{:.0}px", cfg.padding),
    );
    body_tampilan.append(&row);
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        let val = padding_val.clone();
        padding.connect_value_changed(move |s| {
            if syncing.get() {
                return;
            }
            let v = s.value().round();
            val.set_label(&format!("{v:.0}px"));
            commit_settings(&shared, SettingsChange::RELAYOUT, |st| {
                st.cfg.padding = v;
            });
        });
    }

    let font_pct = (cfg.font_scale * 100.0).round();
    let (row, font_scale, font_scale_val) = slider_row(
        "Skala font",
        75.0,
        150.0,
        5.0,
        font_pct,
        &format!("{font_pct:.0}%"),
    );
    body_tampilan.append(&row);
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        let val = font_scale_val.clone();
        font_scale.connect_value_changed(move |s| {
            if syncing.get() {
                return;
            }
            let p = s.value().round();
            val.set_label(&format!("{p:.0}%"));
            commit_settings(&shared, SettingsChange::RELAYOUT, |st| {
                st.cfg.font_scale = p / 100.0;
            });
        });
    }
    root.append(&sec_tampilan);

    // ══════════════════════════════════════════════════════════════
    // 5. Posisi & Top Bar
    // ══════════════════════════════════════════════════════════════
    let (sec_posisi, body_posisi) = section(
        "Posisi & Top Bar",
        "Atur tampil/tidaknya widget di desktop, letaknya di layar, serta format jam yang tampil di panel atas GNOME.",
    );

    let show_widget = make_switch(cfg.show_widget);
    body_posisi.append(&field_row("Tampilkan widget di desktop", &show_widget));
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        show_widget.connect_active_notify(move |sw| {
            let on = sw.is_active();
            apply(&shared, &syncing, SettingsChange::RELAYOUT, |st| {
                st.cfg.show_widget = on;
            });
        });
    }
    body_posisi.append(&small_label(
        "Matikan untuk menyembunyikan widget di desktop. Indikator top bar, notifikasi, dan jendela Pengaturan ini tetap berjalan; nyalakan lagi kapan saja untuk menampilkan widget.",
        "hint",
    ));

    let position = gtk::DropDown::from_strings(&WidgetPosition::LABELS);
    position.set_selected(cfg.position.index());
    position.set_valign(gtk::Align::Center);
    body_posisi.append(&field_row("Posisi widget", &position));
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        position.connect_selected_notify(move |dd| {
            let idx = dd.selected();
            apply(&shared, &syncing, SettingsChange::REPOSITION, |st| {
                st.cfg.position = WidgetPosition::from_index(idx);
            });
        });
    }

    let margin_x = make_spin(0.0, 2000.0, 1.0, 0, 6);
    margin_x.set_value(cfg.margin_x as f64);
    body_posisi.append(&field_row("Margin X (px)", &margin_x));
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        margin_x.connect_value_changed(move |s| {
            let v = (s.value().round() as i32).clamp(0, 2000);
            apply(&shared, &syncing, SettingsChange::REPOSITION, |st| {
                st.cfg.margin_x = v;
            });
        });
    }

    let margin_y = make_spin(0.0, 2000.0, 1.0, 0, 6);
    margin_y.set_value(cfg.margin_y as f64);
    body_posisi.append(&field_row("Margin Y (px)", &margin_y));
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        margin_y.connect_value_changed(move |s| {
            let v = (s.value().round() as i32).clamp(0, 2000);
            apply(&shared, &syncing, SettingsChange::REPOSITION, |st| {
                st.cfg.margin_y = v;
            });
        });
    }
    body_posisi.append(&small_label(
        "Margin dihitung dari area kerja (di luar top bar/dock). Mengubah posisi/margin mereset posisi hasil geser manual. Widget bisa digeser dengan Mode Geser (klik kanan) atau Alt + drag.",
        "hint",
    ));

    let separator = gtk::DropDown::from_strings(&TimeSeparator::LABELS);
    separator.set_selected(cfg.time_separator.index());
    separator.set_valign(gtk::Align::Center);
    body_posisi.append(&field_row("Pemisah jam di top bar", &separator));
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        separator.connect_selected_notify(move |dd| {
            let idx = dd.selected();
            apply(&shared, &syncing, SettingsChange::NONE, |st| {
                st.cfg.time_separator = TimeSeparator::from_index(idx);
            });
        });
    }
    body_posisi.append(&small_label(
        "Contoh top bar: “Maghrib: 17.40” (titik) atau “Maghrib: 17:40” (titik dua).",
        "hint",
    ));

    let show_imsak = make_switch(cfg.show_imsak);
    body_posisi.append(&field_row("Tampilkan baris Imsak di widget", &show_imsak));
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        show_imsak.connect_active_notify(move |sw| {
            let on = sw.is_active();
            apply(&shared, &syncing, SettingsChange::RELAYOUT, |st| {
                st.cfg.show_imsak = on;
            });
        });
    }

    let show_terbit = make_switch(cfg.show_terbit);
    body_posisi.append(&field_row("Tampilkan baris Terbit di widget", &show_terbit));
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        show_terbit.connect_active_notify(move |sw| {
            let on = sw.is_active();
            apply(&shared, &syncing, SettingsChange::RELAYOUT, |st| {
                st.cfg.show_terbit = on;
            });
        });
    }

    let show_syuruq = make_switch(cfg.show_syuruq);
    body_posisi.append(&field_row("Tampilkan baris Syuruq di widget", &show_syuruq));
    {
        let shared = shared.clone();
        let syncing = syncing.clone();
        show_syuruq.connect_active_notify(move |sw| {
            let on = sw.is_active();
            apply(&shared, &syncing, SettingsChange::RELAYOUT, |st| {
                st.cfg.show_syuruq = on;
            });
        });
    }
    root.append(&sec_posisi);

    // Catatan kaki
    let footer = small_label(
        "Konfigurasi tersimpan di ~/.config/sholat-widget/config.json · Menutup jendela ini tidak mematikan widget maupun indikator top bar.",
        "hint",
    );
    footer.set_margin_bottom(6);
    root.append(&footer);

    let ui = Rc::new(SettingsUi {
        window,
        syncing,
        ashar_drop,
        offsets,
        subuh_angle,
        isya_angle,
        loc_mode,
        manual_box,
        manual_name,
        manual_lat,
        manual_lon,
        manual_elev,
        auto_note,
        notify_before,
        notify_before_min,
        notify_at,
        opacity,
        opacity_val,
        bg_btn,
        text_btn,
        accent_btn,
        radius,
        radius_val,
        padding,
        padding_val,
        font_scale,
        font_scale_val,
        position,
        margin_x,
        margin_y,
        separator,
        show_widget,
        show_imsak,
        show_terbit,
        show_syuruq,
    });
    *ui_slot.borrow_mut() = Some(Rc::downgrade(&ui));
    ui
}

/// Minta refresh lokasi otomatis (dipakai saat beralih ke mode Otomatis/reset).
fn refresh_auto_location(shared: &Rc<RefCell<AppState>>) {
    if shared.borrow().cfg.location_mode == LocationMode::Auto {
        spawn_location_fetch(shared, false);
    }
}

/// Jadwalkan reposisi widget setelah perubahan layout dari Reset.
fn schedule_reposition(shared: &Rc<RefCell<AppState>>) {
    for delay in [60u64, 220u64] {
        let shared2 = shared.clone();
        gtk::glib::timeout_add_local_once(Duration::from_millis(delay), move || {
            let mut st = shared2.borrow_mut();
            st.position_widget();
        });
    }
}
