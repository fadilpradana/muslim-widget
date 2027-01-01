//! Jendela Pengaturan Muslim Widget dengan 7 tab dan live preview ke widget.
//!
//! Semua kontrol langsung memanggil `commit_settings` sehingga perubahan
//! tersimpan otomatis ke `~/.config/muslim-widget/config.json`, jadwal dihitung
//! ulang, dan widget di desktop langsung berubah tanpa tombol Simpan.

#![allow(deprecated)] // GtkColorButton masih tersedia & berfungsi di GTK 4.14

use crate::config::{AsharMethod, LocationMode, TimeSeparator, WidgetPosition};
use crate::theme;
use crate::{commit_settings, spawn_events_fetch, spawn_location_fetch, spawn_update_check, spawn_update_install, AppState, SettingsChange};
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
    popup_opacity: gtk::Scale,
    popup_opacity_val: gtk::Label,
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
    show_title: gtk::Switch,
    show_hijri: gtk::Switch,
    show_calendar: gtk::Switch,
    show_countdown: gtk::Switch,
    show_holidays: gtk::Switch,
    show_agenda: gtk::Switch,
    gcal_enabled: gtk::Switch,
    gcal_url: gtk::Entry,
    pub events_note: gtk::Label,
    hijri_offset: gtk::SpinButton,
    show_imsak: gtk::Switch,
    show_terbit: gtk::Switch,
    show_syuruq: gtk::Switch,
    check_updates: gtk::Switch,
    auto_update: gtk::Switch,
    pub update_status: gtk::Label,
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
    let (cfg, auto_label, events_note_text, update_status_text) = {
        let st = shared.borrow();
        (
            st.cfg.clone(),
            st.auto_location.label.clone(),
            st.events_status.clone(),
            st.update_status.clone(),
        )
    };

    ui.syncing.set(true);

    // Umum
    ui.show_title.set_active(cfg.show_title);
    ui.show_hijri.set_active(cfg.show_hijri);
    ui.show_calendar.set_active(cfg.show_calendar);
    ui.show_countdown.set_active(cfg.show_countdown);
    ui.show_holidays.set_active(cfg.show_holidays);
    ui.show_agenda.set_active(cfg.show_agenda);
    ui.gcal_enabled.set_active(cfg.gcal_enabled);
    ui.gcal_url.set_text(&cfg.gcal_ics_url);
    ui.events_note.set_label(&events_note_text);
    ui.hijri_offset.set_value(cfg.hijri_offset_days as f64);
    ui.show_imsak.set_active(cfg.show_imsak);
    ui.show_terbit.set_active(cfg.show_terbit);
    ui.show_syuruq.set_active(cfg.show_syuruq);
    ui.separator.set_selected(cfg.time_separator.index());
    ui.check_updates.set_active(cfg.check_updates);
    ui.auto_update.set_active(cfg.auto_update);
    ui.auto_update.set_sensitive(cfg.check_updates);
    ui.update_status.set_label(&update_status_text);

    // Hisab
    ui.ashar_drop.set_selected(cfg.ashar_method.index());
    for (i, spin) in ui.offsets.iter().enumerate() {
        spin.set_value(cfg.offsets.get(i) as f64);
    }
    ui.subuh_angle.set_value(cfg.subuh_angle);
    ui.isya_angle.set_value(cfg.isya_angle);

    // Lokasi
    ui.loc_mode.set_selected(cfg.location_mode.index());
    ui.manual_name.set_text(&cfg.manual_location.name);
    ui.manual_lat.set_value(cfg.manual_location.lat);
    ui.manual_lon.set_value(cfg.manual_location.lon);
    ui.manual_elev.set_value(cfg.manual_location.elevation_m);
    ui.manual_box
        .set_visible(cfg.location_mode == LocationMode::Manual);
    ui.auto_note
        .set_label(&format!("Lokasi otomatis saat ini: {auto_label}"));

    // Notifikasi
    ui.notify_before.set_active(cfg.notify_before_enabled);
    ui.notify_before_min
        .set_value(cfg.notify_before_minutes as f64);
    ui.notify_before_min
        .set_sensitive(cfg.notify_before_enabled);
    ui.notify_at.set_active(cfg.notify_at_time);

    // Tampilan
    let opacity_pct = (cfg.opacity * 100.0).round();
    ui.opacity.set_value(opacity_pct);
    ui.opacity_val.set_label(&format!("{opacity_pct:.0}%"));
    let popup_pct = (cfg.popup_opacity * 100.0).round();
    ui.popup_opacity.set_value(popup_pct);
    ui.popup_opacity_val.set_label(&format!("{popup_pct:.0}%"));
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

    // Posisi Widget
    ui.show_widget.set_active(cfg.show_widget);
    ui.position.set_selected(cfg.position.index());
    ui.margin_x.set_value(cfg.margin_x as f64);
    ui.margin_y.set_value(cfg.margin_y as f64);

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

fn make_tab(title: &str) -> (gtk::ScrolledWindow, gtk::Box) {
    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scrolled.set_hexpand(true);
    scrolled.set_vexpand(true);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 14);
    root.add_css_class("tab-root");
    scrolled.set_child(Some(&root));
    let _ = title;
    (scrolled, root)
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
    sc.set_size_request(180, -1);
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

fn make_slider_cb(
    shared: &Rc<RefCell<AppState>>,
    syncing: &Rc<Cell<bool>>,
    scale: &gtk::Scale,
    value_label: &gtk::Label,
    change: SettingsChange,
    suffix: &'static str,
    apply_val: impl Fn(&mut AppState, f64) + 'static,
) {
    let shared = shared.clone();
    let syncing = syncing.clone();
    let val = value_label.clone();
    scale.connect_value_changed(move |s| {
        if syncing.get() {
            return;
        }
        let v = s.value().round();
        val.set_label(&format!("{v:.0}{suffix}"));
        commit_settings(&shared, change, |st| apply_val(st, v));
    });
}

// ── Pembangun jendela Pengaturan ──────────────────────────────────

fn build_settings(app: &gtk::Application, shared: &Rc<RefCell<AppState>>) -> Rc<SettingsUi> {
    let cfg = shared.borrow().cfg.clone();
    let syncing = Rc::new(Cell::new(false));

    // Weak reference ke SettingsUi untuk callback yang butuh sync ulang.
    let ui_slot: Rc<RefCell<Option<Weak<SettingsUi>>>> = Rc::new(RefCell::new(None));

    let window = gtk::ApplicationWindow::new(app);
    window.set_title(Some("Muslim Widget — Pengaturan"));
    window.set_default_size(640, 760);
    window.set_resizable(true);
    window.set_hide_on_close(true);

    let notebook = gtk::Notebook::new();
    notebook.set_tab_pos(gtk::PositionType::Top);
    notebook.set_scrollable(true);
    notebook.set_hexpand(true);
    notebook.set_vexpand(true);
    window.set_child(Some(&notebook));

    // ══════════════════════════════════════════════════════════════
    // TAB 1 — UMUM
    // ══════════════════════════════════════════════════════════════
    let (tab_umum, root_umum) = make_tab("Umum");
    let show_title;
    let show_hijri;
    let show_calendar;
    let show_countdown;
    let hijri_offset;
    let show_imsak;
    let show_terbit;
    let show_syuruq;
    {
        let (sec, body) = section(
            "Widget Desktop",
            "Atur apa yang tampil di widget desktop. Perubahan langsung diterapkan (live preview) dan tersimpan otomatis.",
        );

        show_title = make_switch(cfg.show_title);
        body.append(&field_row("Tampilkan judul widget (Jadwal Salat)", &show_title));
        {
            let shared = shared.clone();
            let syncing = syncing.clone();
            show_title.connect_active_notify(move |sw| {
                let on = sw.is_active();
                apply(&shared, &syncing, SettingsChange::RELAYOUT, |st| {
                    st.cfg.show_title = on;
                });
            });
        }

        show_hijri = make_switch(cfg.show_hijri);
        body.append(&field_row("Tampilkan tanggal Hijriah", &show_hijri));
        {
            let shared = shared.clone();
            let syncing = syncing.clone();
            show_hijri.connect_active_notify(move |sw| {
                let on = sw.is_active();
                apply(&shared, &syncing, SettingsChange::RELAYOUT, |st| {
                    st.cfg.show_hijri = on;
                });
            });
        }

        hijri_offset = make_spin(-2.0, 2.0, 1.0, 0, 4);
        hijri_offset.set_value(cfg.hijri_offset_days as f64);
        body.append(&field_row(
            "Koreksi hari Hijriah (-2 s.d. +2)",
            &hijri_offset,
        ));
        {
            let shared = shared.clone();
            let syncing = syncing.clone();
            hijri_offset.connect_value_changed(move |s| {
                let v = (s.value().round() as i32).clamp(-2, 2);
                apply(&shared, &syncing, SettingsChange::NONE, |st| {
                    st.cfg.hijri_offset_days = v;
                });
            });
        }
        body.append(&small_label(
            "Tanggal Hijriah dihitung 100% offline (algoritma Kuwaiti/Tabular Islamic). Gunakan koreksi -2..+2 hari untuk menyesuaikan dengan hasil rukyat/hisab pemerintah. Tanggal juga tampil di dropdown top bar.",
            "hint",
        ));

        show_calendar = make_switch(cfg.show_calendar);
        body.append(&field_row("Tampilkan kalender Hijriah bulanan", &show_calendar));
        {
            let shared = shared.clone();
            let syncing = syncing.clone();
            show_calendar.connect_active_notify(move |sw| {
                let on = sw.is_active();
                apply(&shared, &syncing, SettingsChange::RELAYOUT, |st| {
                    st.cfg.show_calendar = on;
                });
            });
        }
        body.append(&small_label(
            "Kalender satu bulan (Masehi + Hijriah digabung) tampil di bagian bawah widget, dengan tanggal hari ini disorot.",
            "hint",
        ));

        show_countdown = make_switch(cfg.show_countdown);
        body.append(&field_row("Tampilkan hitung mundur sholat berikutnya", &show_countdown));
        {
            let shared = shared.clone();
            let syncing = syncing.clone();
            show_countdown.connect_active_notify(move |sw| {
                let on = sw.is_active();
                apply(&shared, &syncing, SettingsChange::RELAYOUT, |st| {
                    st.cfg.show_countdown = on;
                });
            });
        }
        body.append(&small_label(
            "Kotak “Menuju <nama sholat>” beserta hitung mundurnya bisa disembunyikan bila tidak diperlukan.",
            "hint",
        ));

        show_imsak = make_switch(cfg.show_imsak);
        body.append(&field_row("Tampilkan baris Imsak di widget", &show_imsak));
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

        show_terbit = make_switch(cfg.show_terbit);
        body.append(&field_row("Tampilkan baris Terbit di widget", &show_terbit));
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

        show_syuruq = make_switch(cfg.show_syuruq);
        body.append(&field_row("Tampilkan baris Syuruq di widget", &show_syuruq));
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

        root_umum.append(&sec);
    }
    let separator;
    {
        let (sec, body) = section(
            "Top Bar GNOME",
            "Indikator top bar menampilkan sholat wajib berikutnya, mis. “Maghrib 17:40”.",
        );

        separator = gtk::DropDown::from_strings(&TimeSeparator::LABELS);
        separator.set_selected(cfg.time_separator.index());
        separator.set_valign(gtk::Align::Center);
        body.append(&field_row("Format jam di top bar", &separator));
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
        body.append(&small_label(
            "Contoh di top bar: “Maghrib 17.40” (titik) atau “Maghrib 17:40” (titik dua) — tanpa titik dua setelah nama sholat. Transparansi panel dropdown bisa diatur di tab Tampilan.",
            "hint",
        ));
        root_umum.append(&sec);
    }
    let check_updates;
    let auto_update;
    let update_status;
    {
        let (sec, body) = section(
            "Update Aplikasi",
            "Muslim Widget memeriksa rilis baru di GitHub secara berkala (tiap 6 jam) dan memberi notifikasi bila ada versi terbaru.",
        );

        check_updates = make_switch(cfg.check_updates);
        body.append(&field_row("Periksa update & beri tahu bila ada versi baru", &check_updates));

        auto_update = make_switch(cfg.auto_update);
        auto_update.set_sensitive(cfg.check_updates);
        body.append(&field_row("Auto update (unduh & pasang otomatis)", &auto_update));

        {
            let shared = shared.clone();
            let syncing = syncing.clone();
            let auto_sw = auto_update.clone();
            check_updates.connect_active_notify(move |sw| {
                let on = sw.is_active();
                if syncing.get() {
                    return;
                }
                if !on {
                    auto_sw.set_active(false);
                }
                auto_sw.set_sensitive(on);
                apply(&shared, &syncing, SettingsChange::NONE, |st| {
                    st.cfg.check_updates = on;
                    if !on {
                        st.cfg.auto_update = false;
                    }
                });
                if on {
                    spawn_update_check(&shared, false);
                }
            });
        }
        {
            let shared = shared.clone();
            let syncing = syncing.clone();
            auto_update.connect_active_notify(move |sw| {
                let on = sw.is_active();
                apply(&shared, &syncing, SettingsChange::NONE, |st| {
                    st.cfg.auto_update = on;
                });
                if on && !syncing.get() {
                    spawn_update_check(&shared, false);
                }
            });
        }

        let btn_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let check_btn = gtk::Button::with_label("Cek Update Sekarang");
        check_btn.add_css_class("accent-button");
        {
            let shared = shared.clone();
            check_btn.connect_clicked(move |_| {
                spawn_update_check(&shared, true);
            });
        }
        btn_row.append(&check_btn);

        let install_btn = gtk::Button::with_label("Unduh & Pasang Update");
        {
            let shared = shared.clone();
            install_btn.connect_clicked(move |_| {
                let info = {
                    let mut st = shared.borrow_mut();
                    if st.update_checking || st.update_installing {
                        return;
                    }
                    let Some(info) = st.update_info.clone() else {
                        let status =
                            "Belum ada informasi rilis. Jalankan “Cek Update Sekarang” terlebih dahulu."
                                .to_string();
                        st.update_status = status.clone();
                        if let Some(su) = &st.settings_ui {
                            su.update_status.set_label(&status);
                        }
                        return;
                    };
                    if !crate::update::is_newer(&info.version, crate::update::CURRENT_VERSION) {
                        let status = format!(
                            "Versi v{} sudah terbaru.",
                            crate::update::CURRENT_VERSION
                        );
                        st.update_status = status.clone();
                        if let Some(su) = &st.settings_ui {
                            su.update_status.set_label(&status);
                        }
                        return;
                    }
                    if !crate::update::auto_update_supported(Some(&info)) {
                        let kind = crate::update::detect_install_kind();
                        let reason = match kind {
                            crate::update::InstallKind::Unsupported(r) => r,
                            _ => "aset update otomatis tidak tersedia pada rilis ini".to_string(),
                        };
                        let status = format!("Update manual diperlukan: {reason}.");
                        st.update_status = status.clone();
                        if let Some(su) = &st.settings_ui {
                            su.update_status.set_label(&status);
                        }
                        return;
                    }
                    st.update_installing = true;
                    let status = format!(
                        "Mengunduh & memasang update v{}...",
                        info.version
                    );
                    st.update_status = status.clone();
                    if let Some(su) = &st.settings_ui {
                        su.update_status.set_label(&status);
                    }
                    info
                };
                spawn_update_install(&shared, info);
            });
        }
        btn_row.append(&install_btn);

        let release_btn = gtk::Button::with_label("Buka Halaman Rilis");
        {
            release_btn.connect_clicked(move |_| {
                let _ = gtk::gio::AppInfo::launch_default_for_uri(
                    crate::update::RELEASES_URL,
                    None::<&gtk::gio::AppLaunchContext>,
                );
            });
        }
        btn_row.append(&release_btn);
        body.append(&btn_row);

        update_status = small_label(
            &shared.borrow().update_status,
            "hint",
        );
        body.append(&update_status);

        body.append(&small_label(
            "Auto update berlaku untuk AppImage / binary Linux, installer Windows, dan aplikasi .app macOS. Pemasangan sistem (.deb/.rpm di /usr) tidak ditimpa otomatis — perbarui lewat manajer paket atau unduh dari halaman rilis.",
            "hint",
        ));
        root_umum.append(&sec);
    }
    {
        let footer = small_label(
            "Konfigurasi tersimpan di ~/.config/muslim-widget/config.json · Menutup jendela ini tidak mematikan widget maupun indikator top bar.",
            "hint",
        );
        footer.set_margin_bottom(6);
        root_umum.append(&footer);
    }

    // ══════════════════════════════════════════════════════════════
    // TAB 2 — HISAB
    // ══════════════════════════════════════════════════════════════
    let ashar_drop;
    let mut offsets: Vec<gtk::SpinButton> = Vec::new();
    let subuh_angle;
    let isya_angle;
    let (tab_hisab, root_hisab) = make_tab("Hisab");
    {
        let (sec, body) = section(
            "Hisab Kemenag RI (default)",
            "Default Kemenag RI: Subuh -20°, Isya -18°, Ashar Syafi'i, ihtiyat ±2 menit, Imsak 10 menit sebelum Subuh, Syuruq 15 menit setelah Terbit. Terbit/Maghrib memakai refraksi 0,833° + dip 0,0347 × √elevasi.",
        );
        let badge = gtk::Label::new(Some("Metode aktif: Kemenag RI"));
        badge.add_css_class("method-badge");
        badge.set_halign(gtk::Align::Start);
        body.append(&badge);

        ashar_drop = gtk::DropDown::from_strings(&AsharMethod::LABELS);
        ashar_drop.set_selected(cfg.ashar_method.index());
        ashar_drop.set_valign(gtk::Align::Center);
        body.append(&field_row("Mazhab / Koreksi Ashar", &ashar_drop));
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

        body.append(&small_label(
            "Koreksi menit manual per waktu (-15 s.d. +15 menit)",
            "section-desc",
        ));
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
            body.append(&row);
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
        body.append(&small_label(
            "Syuruq = saat matahari sudah terbit penuh, dihitung 15 menit setelah Terbit (default). Offset Syuruq bisa disesuaikan di atas.",
            "hint",
        ));

        subuh_angle = make_spin(-30.0, -5.0, 0.5, 1, 6);
        subuh_angle.set_value(cfg.subuh_angle);
        body.append(&field_row("Sudut Subuh (°)", &subuh_angle));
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

        isya_angle = make_spin(-30.0, -5.0, 0.5, 1, 6);
        isya_angle.set_value(cfg.isya_angle);
        body.append(&field_row("Sudut Isya (°)", &isya_angle));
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
        body.append(&small_label(
            "Koreksi lanjutan opsional. Sudut negatif berarti di bawah ufuk; default Kemenag RI: Subuh -20.0°, Isya -18.0°.",
            "hint",
        ));

        let reset_btn = gtk::Button::with_label("Reset ke Default Kemenag");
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
                    st.cfg.widget_x = None;
                    st.cfg.widget_y = None;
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
        body.append(&reset_btn);
        body.append(&small_label(
            "Reset mengembalikan metode, offset, sudut, dan lokasi ke default Kemenag RI. Tampilan, notifikasi, dan preferensi lain tidak diubah.",
            "hint",
        ));
        root_hisab.append(&sec);
    }

    // ══════════════════════════════════════════════════════════════
    // TAB 3 — LOKASI
    // ══════════════════════════════════════════════════════════════
    let loc_mode;
    let manual_box;
    let manual_name;
    let manual_lat;
    let manual_lon;
    let manual_elev;
    let auto_note;
    let (tab_lokasi, root_lokasi) = make_tab("Lokasi");
    {
        let (sec, body) = section(
            "Lokasi",
            "Pilih Manual (sangat disarankan bila IP ISP meleset ke ibu kota provinsi) atau Otomatis via IP Geolocation.",
        );

        loc_mode = gtk::DropDown::from_strings(&LocationMode::LABELS);
        loc_mode.set_selected(cfg.location_mode.index());
        loc_mode.set_valign(gtk::Align::Center);
        body.append(&field_row("Sumber lokasi", &loc_mode));

        auto_note = small_label(
            &format!(
                "Lokasi otomatis saat ini: {}",
                shared.borrow().auto_location.label
            ),
            "hint",
        );
        body.append(&auto_note);

        let refresh_btn = gtk::Button::with_label("Refresh Lokasi Sekarang");
        refresh_btn.set_halign(gtk::Align::Start);
        {
            let shared = shared.clone();
            let note = auto_note.clone();
            refresh_btn.connect_clicked(move |_| {
                note.set_label("Memperbarui lokasi otomatis di latar…");
                spawn_location_fetch(&shared, true);
            });
        }
        body.append(&refresh_btn);
        body.append(&small_label(
            "Mode Manual memakai koordinat di bawah; tombol Refresh hanya memperbarui lokasi otomatis (IP).",
            "hint",
        ));

        manual_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        manual_box.set_visible(cfg.location_mode == LocationMode::Manual);

        manual_name = gtk::Entry::new();
        manual_name.set_text(&cfg.manual_location.name);
        manual_name.set_placeholder_text(Some("contoh: Baturaja Timur"));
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

        manual_lat = make_spin(-90.0, 90.0, 0.01, 4, 10);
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

        manual_lon = make_spin(-180.0, 180.0, 0.01, 4, 10);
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

        manual_elev = make_spin(-500.0, 5000.0, 10.0, 0, 8);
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
        body.append(&manual_box);
        body.append(&small_label(
            "Elevasi memengaruhi koreksi dip 0,0347 × √elevasi (meter) untuk Terbit & Maghrib. Koordinat contoh Baturaja Timur, OKU: -4.12, 104.17, 50 m.",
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
        root_lokasi.append(&sec);
    }

    // ══════════════════════════════════════════════════════════════
    // TAB 4 — NOTIFIKASI
    // ══════════════════════════════════════════════════════════════
    let notify_before;
    let notify_before_min;
    let notify_at;
    let (tab_notif, root_notif) = make_tab("Notifikasi");
    {
        let (sec, body) = section(
            "Notifikasi Salat",
            "Notifikasi desktop untuk 5 salat wajib (Subuh, Dzuhur, Ashar, Maghrib, Isya). Dideduplikasi persisten per tanggal + nama salat + jenis notifikasi.",
        );

        notify_before = make_switch(cfg.notify_before_enabled);
        body.append(&field_row(
            "Aktifkan pengingat sebelum adzan",
            &notify_before,
        ));
        notify_before_min = make_spin(1.0, 120.0, 1.0, 0, 5);
        notify_before_min.set_value(cfg.notify_before_minutes as f64);
        notify_before_min.set_sensitive(cfg.notify_before_enabled);
        body.append(&field_row(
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

        notify_at = make_switch(cfg.notify_at_time);
        body.append(&field_row("Notifikasi tepat waktu salat", &notify_at));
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
        let test_btn = gtk::Button::with_label("Tes Notifikasi");
        test_btn.add_css_class("accent-button");
        let test_note = gtk::Label::new(Some(""));
        test_note.add_css_class("hint");
        test_note.set_halign(gtk::Align::Start);
        test_note.set_hexpand(true);
        test_note.set_wrap(true);
        test_note.set_xalign(0.0);
        test_row.append(&test_btn);
        test_row.append(&test_note);
        body.append(&test_row);
        {
            let note = test_note.clone();
            test_btn.connect_clicked(move |_| {
                if crate::notify::send_test() {
                    note.set_label("Terkirim — cek banner notifikasi di bagian atas layar.");
                } else {
                    note.set_label("Gagal mengirim. Pastikan layanan notifikasi desktop aktif.");
                }
            });
        }
        body.append(&small_label(
            "Jika banner tidak muncul saat tes: pastikan Jangan Ganggu (Do Not Disturb) tidak aktif di menu cepat GNOME, tidak ada aplikasi layar penuh yang menahan banner, dan layar tidak terkunci. Notifikasi dikirim dengan appname “Muslim Widget” (notify-rust, fallback notify-send).",
            "hint",
        ));
        body.append(&small_label(
            "Saat laptop bangun dari tidur, notifikasi hanya dikirim bila masih dalam jendela toleransi ≤60 detik dari waktu pemicu, sehingga notifikasi yang terlewat tidak ditembakkan bertubi-tubi.",
            "hint",
        ));
        root_notif.append(&sec);
    }

    // ══════════════════════════════════════════════════════════════
    // TAB 5 — KALENDER: HARI LIBUR & GOOGLE CALENDAR (GMAIL)
    // ══════════════════════════════════════════════════════════════
    let show_holidays;
    let show_agenda;
    let gcal_enabled;
    let gcal_url;
    let events_note;
    let (tab_kalender, root_kalender) = make_tab("Kalender");
    {
        let (sec, body) = section(
            "Hari Libur & Kalender Google (Gmail)",
            "Hari libur nasional Indonesia diambil dari kalender publik Google “Hari libur di Indonesia” (tersedia juga cadangan offline 2025–2027). Event lain bisa dihubungkan ke Google Calendar/Gmail lewat URL iCal.",
        );

        show_holidays = make_switch(cfg.show_holidays);
        body.append(&field_row(
            "Tampilkan hari libur nasional Indonesia",
            &show_holidays,
        ));
        {
            let shared = shared.clone();
            let syncing = syncing.clone();
            show_holidays.connect_active_notify(move |sw| {
                let on = sw.is_active();
                apply(&shared, &syncing, SettingsChange::NONE, |st| {
                    st.cfg.show_holidays = on;
                });
                if on {
                    spawn_events_fetch(&shared, true);
                }
            });
        }
        body.append(&small_label(
            "Hari libur ditandai titik kuning di kalender dan muncul di daftar agenda di bawah kalender.",
            "hint",
        ));

        show_agenda = make_switch(cfg.show_agenda);
        body.append(&field_row(
            "Tampilkan daftar agenda di bawah kalender",
            &show_agenda,
        ));
        {
            let shared = shared.clone();
            let syncing = syncing.clone();
            show_agenda.connect_active_notify(move |sw| {
                let on = sw.is_active();
                apply(&shared, &syncing, SettingsChange::NONE, |st| {
                    st.cfg.show_agenda = on;
                });
            });
        }
        body.append(&small_label(
            "Agenda menampilkan maksimal 5 hari libur/event terdekat mulai hari ini sampai akhir bulan berjalan.",
            "hint",
        ));

        let url_label = small_label("URL iCal/ICS Google Calendar (Gmail)", "field-label");
        body.append(&url_label);
        gcal_url = gtk::Entry::new();
        gcal_url.set_placeholder_text(Some(
            "https://calendar.google.com/calendar/ical/.../private-.../basic.ics",
        ));
        gcal_url.set_text(&cfg.gcal_ics_url);
        gcal_url.set_width_chars(46);
        gcal_url.set_max_length(2048);
        gcal_url.set_hexpand(true);
        body.append(&gcal_url);
        {
            let shared = shared.clone();
            let syncing = syncing.clone();
            gcal_url.connect_changed(move |e| {
                let text = e.text().to_string();
                apply(&shared, &syncing, SettingsChange::NONE, |st| {
                    st.cfg.gcal_ics_url = text;
                });
            });
        }

        gcal_enabled = make_switch(cfg.gcal_enabled);
        body.append(&field_row(
            "Sinkronkan Google Calendar (Gmail)",
            &gcal_enabled,
        ));

        events_note = small_label(
            &shared.borrow().events_status,
            "hint",
        );
        body.append(&events_note);

        let sync_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let sync_btn = gtk::Button::with_label("Sinkronkan Sekarang");
        sync_btn.add_css_class("accent-button");
        sync_row.append(&sync_btn);
        body.append(&sync_row);
        {
            let shared = shared.clone();
            let syncing = syncing.clone();
            let entry = gcal_url.clone();
            let note = events_note.clone();
            sync_btn.connect_clicked(move |_| {
                if syncing.get() {
                    return;
                }
                let url = entry.text().to_string();
                commit_settings(&shared, SettingsChange::NONE, |st| {
                    st.cfg.gcal_ics_url = url;
                });
                let st = shared.borrow();
                let gcal_on = st.cfg.gcal_enabled && !st.cfg.gcal_ics_url.trim().is_empty();
                if st.cfg.show_holidays || gcal_on {
                    drop(st);
                    note.set_label("Menyinkronkan hari libur & Google Calendar di latar…");
                    spawn_events_fetch(&shared, true);
                } else {
                    drop(st);
                    note.set_label(
                        "Aktifkan “Tampilkan hari libur” atau “Sinkronkan Google Calendar” terlebih dahulu.",
                    );
                }
            });
        }
        {
            let shared = shared.clone();
            let syncing = syncing.clone();
            let entry = gcal_url.clone();
            let note = events_note.clone();
            gcal_enabled.connect_active_notify(move |sw| {
                let on = sw.is_active();
                apply(&shared, &syncing, SettingsChange::NONE, |st| {
                    st.cfg.gcal_enabled = on;
                });
                if on {
                    if entry.text().trim().is_empty() {
                        note.set_label(
                            "Tempel URL iCal/ICS Google Calendar terlebih dahulu, lalu klik Sinkronkan Sekarang.",
                        );
                    } else {
                        note.set_label("Menyinkronkan Google Calendar di latar…");
                        spawn_events_fetch(&shared, true);
                    }
                }
            });
        }

        body.append(&small_label(
            "Cara menghubungkan Gmail/Google Calendar: buka calendar.google.com → ikon gerigi “Setelan” → pilih kalender Anda di panel kiri → bagian “Integrasikan kalender” → salin “Alamat rahasia dalam format iCal” → tempel di kolom URL di atas → aktifkan “Sinkronkan Google Calendar (Gmail)” → klik Sinkronkan Sekarang. URL webcal:// dan ICS publik juga didukung.",
            "hint",
        ));
        body.append(&small_label(
            "Event Gmail ditandai titik biru di kalender; hari libur ditandai titik kuning. Semua data di-cache ke ~/.cache/muslim_widget_events.json dan disinkronkan ulang otomatis tiap 6 jam.",
            "hint",
        ));
        root_kalender.append(&sec);
    }

    // ══════════════════════════════════════════════════════════════
    // TAB 6 — TAMPILAN
    // ══════════════════════════════════════════════════════════════
    let opacity;
    let opacity_val;
    let popup_opacity;
    let popup_opacity_val;
    let bg_btn;
    let text_btn;
    let accent_btn;
    let radius;
    let radius_val;
    let padding;
    let padding_val;
    let font_scale;
    let font_scale_val;
    let (tab_tampilan, root_tampilan) = make_tab("Tampilan");
    {
        let (sec, body) = section(
            "Tampilan & Gaya",
            "Kustomisasi kartu widget di desktop dan panel dropdown top bar. Perubahan langsung terlihat (live preview).",
        );

        let opacity_pct = (cfg.opacity * 100.0).round();
        let (row, sc, vl) = slider_row(
            "Opasitas background widget",
            0.0,
            100.0,
            1.0,
            opacity_pct,
            &format!("{opacity_pct:.0}%"),
        );
        opacity = sc;
        opacity_val = vl;
        body.append(&row);
        make_slider_cb(
            shared,
            &syncing,
            &opacity,
            &opacity_val,
            SettingsChange::NONE,
            "%",
            |st, v| st.cfg.opacity = v / 100.0,
        );
        body.append(&small_label(
            "0% = transparan penuh, 100% = pekat. Hanya berlaku untuk background kartu widget (bukan teks).",
            "hint",
        ));

        let popup_pct = (cfg.popup_opacity * 100.0).round();
        let (row, sc, vl) = slider_row(
            "Opasitas panel top bar (dropdown)",
            0.0,
            100.0,
            1.0,
            popup_pct,
            &format!("{popup_pct:.0}%"),
        );
        popup_opacity = sc;
        popup_opacity_val = vl;
        body.append(&row);
        make_slider_cb(
            shared,
            &syncing,
            &popup_opacity,
            &popup_opacity_val,
            SettingsChange::NONE,
            "%",
            |st, v| st.cfg.popup_opacity = v / 100.0,
        );
        body.append(&small_label(
            "Mengatur seberapa transparan panel yang terbuka saat indikator di top bar diklik. 0% = transparan penuh, 100% = pekat.",
            "hint",
        ));

        bg_btn = make_color_button(&cfg.bg_color, "Warna background");
        body.append(&field_row("Warna background", &bg_btn));
        {
            let shared = shared.clone();
            let syncing = syncing.clone();
            bg_btn.connect_color_set(move |btn| {
                let hex = theme::hex_from_gdk(&btn.rgba());
                apply(&shared, &syncing, SettingsChange::NONE, |st| {
                    st.cfg.bg_color = hex;
                });
            });
        }

        text_btn = make_color_button(&cfg.text_color, "Warna teks utama");
        body.append(&field_row("Warna teks utama", &text_btn));
        {
            let shared = shared.clone();
            let syncing = syncing.clone();
            text_btn.connect_color_set(move |btn| {
                let hex = theme::hex_from_gdk(&btn.rgba());
                apply(&shared, &syncing, SettingsChange::NONE, |st| {
                    st.cfg.text_color = hex;
                });
            });
        }

        accent_btn = make_color_button(&cfg.accent_color, "Warna aksen / highlight");
        body.append(&field_row("Warna aksen / highlight", &accent_btn));
        {
            let shared = shared.clone();
            let syncing = syncing.clone();
            accent_btn.connect_color_set(move |btn| {
                let hex = theme::hex_from_gdk(&btn.rgba());
                apply(&shared, &syncing, SettingsChange::NONE, |st| {
                    st.cfg.accent_color = hex;
                });
            });
        }

        let (row, sc, vl) = slider_row(
            "Border radius",
            0.0,
            40.0,
            1.0,
            cfg.border_radius,
            &format!("{:.0}px", cfg.border_radius),
        );
        radius = sc;
        radius_val = vl;
        body.append(&row);
        make_slider_cb(
            shared,
            &syncing,
            &radius,
            &radius_val,
            SettingsChange::RELAYOUT,
            "px",
            |st, v| st.cfg.border_radius = v,
        );

        let (row, sc, vl) = slider_row(
            "Padding",
            4.0,
            32.0,
            1.0,
            cfg.padding,
            &format!("{:.0}px", cfg.padding),
        );
        padding = sc;
        padding_val = vl;
        body.append(&row);
        make_slider_cb(
            shared,
            &syncing,
            &padding,
            &padding_val,
            SettingsChange::RELAYOUT,
            "px",
            |st, v| st.cfg.padding = v,
        );

        let font_pct = (cfg.font_scale * 100.0).round();
        let (row, sc, vl) = slider_row(
            "Skala font",
            75.0,
            150.0,
            5.0,
            font_pct,
            &format!("{font_pct:.0}%"),
        );
        font_scale = sc;
        font_scale_val = vl;
        body.append(&row);
        make_slider_cb(
            shared,
            &syncing,
            &font_scale,
            &font_scale_val,
            SettingsChange::RELAYOUT,
            "%",
            |st, v| st.cfg.font_scale = v / 100.0,
        );
        root_tampilan.append(&sec);
    }

    // ══════════════════════════════════════════════════════════════
    // TAB 6 — POSISI WIDGET
    // ══════════════════════════════════════════════════════════════
    let show_widget;
    let position;
    let margin_x;
    let margin_y;
    let (tab_posisi, root_posisi) = make_tab("Posisi Widget");
    {
        let (sec, body) = section(
            "Posisi & Visibilitas Widget",
            "Atur tampil/tidaknya widget di desktop, sudut default, dan margin. Posisi hasil geser manual (Alt + drag atau Mode Geser) disimpan otomatis ke config.",
        );

        show_widget = make_switch(cfg.show_widget);
        body.append(&field_row("Tampilkan widget di desktop", &show_widget));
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
        body.append(&small_label(
            "Matikan untuk menyembunyikan widget di desktop. Indikator top bar, notifikasi, dan jendela Pengaturan tetap berjalan.",
            "hint",
        ));

        position = gtk::DropDown::from_strings(&WidgetPosition::LABELS);
        position.set_selected(cfg.position.index());
        position.set_valign(gtk::Align::Center);
        body.append(&field_row("Sudut default", &position));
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

        margin_x = make_spin(0.0, 2000.0, 1.0, 0, 6);
        margin_x.set_value(cfg.margin_x as f64);
        body.append(&field_row("Margin X (px)", &margin_x));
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

        margin_y = make_spin(0.0, 2000.0, 1.0, 0, 6);
        margin_y.set_value(cfg.margin_y as f64);
        body.append(&field_row("Margin Y (px)", &margin_y));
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
        body.append(&small_label(
            "Pilihan posisi: Kanan Atas, Kiri Atas, Kanan Tengah, Tengah, Kiri Tengah, Kanan Bawah, Kiri Bawah. Margin dihitung dari area kerja (di luar top bar/dock). Mengubah posisi/margin mereset posisi hasil geser manual. Widget bisa digeser dengan Alt + drag atau Mode Geser dari menu klik kanan.",
            "hint",
        ));

        let reset_pos_btn = gtk::Button::with_label("Reset Posisi");
        reset_pos_btn.set_halign(gtk::Align::Start);
        reset_pos_btn.set_margin_top(2);
        {
            let shared = shared.clone();
            let syncing = syncing.clone();
            reset_pos_btn.connect_clicked(move |_| {
                if syncing.get() {
                    return;
                }
                commit_settings(&shared, SettingsChange::REPOSITION, |st| {
                    st.cfg.widget_x = None;
                    st.cfg.widget_y = None;
                });
            });
        }
        body.append(&reset_pos_btn);
        body.append(&small_label(
            "Reset Posisi menghapus posisi hasil geser manual dan mengembalikan widget ke sudut default + margin di atas.",
            "hint",
        ));
        root_posisi.append(&sec);
    }

    notebook.append_page(&tab_umum, Some(&gtk::Label::new(Some("Umum"))));
    notebook.append_page(&tab_hisab, Some(&gtk::Label::new(Some("Hisab"))));
    notebook.append_page(&tab_lokasi, Some(&gtk::Label::new(Some("Lokasi"))));
    notebook.append_page(&tab_notif, Some(&gtk::Label::new(Some("Notifikasi"))));
    notebook.append_page(&tab_kalender, Some(&gtk::Label::new(Some("Kalender"))));
    notebook.append_page(&tab_tampilan, Some(&gtk::Label::new(Some("Tampilan"))));
    notebook.append_page(&tab_posisi, Some(&gtk::Label::new(Some("Posisi Widget"))));
    notebook.set_current_page(Some(0));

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
        popup_opacity,
        popup_opacity_val,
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
        show_title,
        show_hijri,
        show_calendar,
        show_countdown,
        show_holidays,
        show_agenda,
        gcal_enabled,
        gcal_url,
        events_note,
        hijri_offset,
        show_imsak,
        show_terbit,
        show_syuruq,
        check_updates,
        auto_update,
        update_status,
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
