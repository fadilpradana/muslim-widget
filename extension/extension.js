// Muslim Widget — indikator jadwal salat untuk GNOME Shell 46.
// Membaca ~/.cache/muslim_widget_status.json secara real-time via Gio.FileMonitor
// (dengan fallback timer ringan), lalu menampilkan sholat wajib berikutnya di
// top bar dan dropdown lengkap dengan ikon, tanggal Hijriah, lokasi, dan aksi.

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

const HOME = GLib.get_home_dir();
const CACHE_DIR = GLib.build_filenamev([HOME, '.cache']);
const STATUS_NAME = 'muslim_widget_status.json';
const STATUS_PATH = GLib.build_filenamev([CACHE_DIR, STATUS_NAME]);
const WIDGET_BIN = GLib.build_filenamev([HOME, '.local', 'bin', 'muslim-widget']);
const POLL_FALLBACK_SECONDS = 15;
const ICON_KEYS = new Set([
    'imsak', 'subuh', 'terbit', 'syuruq', 'dzuhur', 'ashar', 'maghrib', 'isya',
]);

function iconKeyForName(name) {
    const key = String(name || '').trim().toLowerCase();
    return ICON_KEYS.has(key) ? key : 'dzuhur';
}

function decodeUtf8(bytes) {
    try {
        return new TextDecoder('utf-8').decode(bytes);
    } catch (_e) {
        return imports.byteArray.toString(bytes);
    }
}

function readStatus() {
    try {
        const [ok, contents] = GLib.file_get_contents(STATUS_PATH);
        if (!ok || !contents)
            return null;
        const data = JSON.parse(decodeUtf8(contents));
        if (!data || typeof data !== 'object' || !data.next_name || !data.next_time)
            return null;
        if (!Array.isArray(data.all_times))
            data.all_times = [];
        if (typeof data.hijri_date !== 'string')
            data.hijri_date = '';
        if (!Array.isArray(data.today_events))
            data.today_events = [];
        if (typeof data.popup_opacity !== 'number' || !Number.isFinite(data.popup_opacity))
            data.popup_opacity = 0.92;
        data.popup_opacity = Math.max(0, Math.min(1, data.popup_opacity));
        return data;
    } catch (_e) {
        return null;
    }
}

class MuslimIndicator extends PanelMenu.Button {
    static {
        GObject.registerClass(this);
    }

    constructor(iconsDir) {
        super(0.0, 'Muslim Widget');
        this._iconsDir = iconsDir;

        // Konten top bar: ikon colorful sholat berikutnya + label "Maghrib: 17.40".
        this._box = new St.BoxLayout({
            style_class: 'mw-panel-box',
            y_align: Clutter.ActorAlign.CENTER,
        });
        this._panelIcon = new St.Icon({
            style_class: 'mw-panel-icon',
            icon_size: 16,
            y_align: Clutter.ActorAlign.CENTER,
            visible: false,
        });
        this._label = new St.Label({
            text: 'Muslim Widget',
            y_expand: true,
            y_align: Clutter.ActorAlign.CENTER,
            style_class: 'mw-panel-label',
        });
        this._box.add_child(this._panelIcon);
        this._box.add_child(this._label);
        this.add_child(this._box);

        this._status = null;
        this._panelIconKey = '';
        this._popupStyle = '';
        this._refreshId = 0;
        this._timeoutId = 0;
        this._openStateId = 0;
        this._monitor = null;
        this._monitorId = 0;

        this._openStateId = this.menu.connect('open-state-changed', (_menu, isOpen) => {
            if (isOpen) {
                this._refresh();
                this._rebuildMenu();
                this._applyPopupOpacity();
            }
        });

        this._refresh();
        // Menu harus berisi item sebelum dibuka: PopupMenu.open() mengabaikan
        // menu kosong sehingga open-state-changed tak pernah terpicu.
        this._rebuildMenu();
        this._applyPopupOpacity();
        this._setupMonitor();

        // Fallback ringan bila FileMonitor melewatkan suatu event.
        this._timeoutId = GLib.timeout_add_seconds(
            GLib.PRIORITY_DEFAULT, POLL_FALLBACK_SECONDS, () => {
                this._refresh();
                return GLib.SOURCE_CONTINUE;
            });
    }

    _setupMonitor() {
        try {
            const dir = Gio.File.new_for_path(CACHE_DIR);
            this._monitor = dir.monitor_directory(Gio.FileMonitorFlags.WATCH_MOVES, null);
            this._monitorId = this._monitor.connect('changed', (_mon, file, other) => {
                const a = file ? file.get_basename() : '';
                const b = other ? other.get_basename() : '';
                if (a.startsWith(STATUS_NAME) || b.startsWith(STATUS_NAME))
                    this._scheduleRefresh();
            });
        } catch (e) {
            logError(e, 'muslim-widget: gagal memantau file status');
        }
    }

    _scheduleRefresh() {
        if (this._refreshId)
            return;
        this._refreshId = GLib.idle_add(GLib.PRIORITY_DEFAULT_IDLE, () => {
            this._refreshId = 0;
            this._refresh();
            if (this.menu.isOpen) {
                this._rebuildMenu();
                this._applyPopupOpacity();
            }
            return GLib.SOURCE_REMOVE;
        });
    }

    _giconFor(name) {
        const key = iconKeyForName(name);
        const file = Gio.File.new_for_path(
            GLib.build_filenamev([this._iconsDir, `${key}.svg`]));
        return new Gio.FileIcon({file});
    }

    _refresh() {
        const status = readStatus();
        this._status = status;

        let text = 'Muslim Widget';
        if (status)
            text = `${status.next_name} ${status.next_time}`;
        if (this._label.text !== text)
            this._label.text = text;

        // Ikon top bar mengikuti sholat wajib berikutnya.
        if (status) {
            const key = iconKeyForName(status.next_name);
            if (key !== this._panelIconKey) {
                this._panelIconKey = key;
                try {
                    this._panelIcon.gicon = this._giconFor(status.next_name);
                } catch (e) {
                    logError(e, 'muslim-widget: gagal memuat ikon top bar');
                }
            }
            if (!this._panelIcon.visible)
                this._panelIcon.visible = true;
        } else {
            this._panelIconKey = '';
            if (this._panelIcon.visible)
                this._panelIcon.visible = false;
        }
    }

    _applyPopupOpacity() {
        const status = this._status || readStatus();
        const alpha = status ? status.popup_opacity : 0.92;
        const style = `background-color: rgba(18, 22, 32, ${alpha.toFixed(3)});`;
        if (this._popupStyle === style)
            return;
        this._popupStyle = style;
        try {
            // Panel dropdown memakai .popup-menu-content (this.menu.box).
            if (this.menu && this.menu.box)
                this.menu.box.set_style(style);
        } catch (e) {
            logError(e, 'muslim-widget: gagal mengatur transparansi popup');
        }
    }

    _rebuildMenu() {
        this.menu.removeAll();

        const status = this._status || readStatus();
        if (!status) {
            const errItem = new PopupMenu.PopupMenuItem('Menunggu data Muslim Widget…', {
                reactive: false,
            });
            errItem.add_style_class_name('mw-info-item');
            this.menu.addMenuItem(errItem);
            this.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
            this._addActions();
            return;
        }

        // ── Header: tanggal Hijriah + lokasi + hitung mundur ───────
        const header = new PopupMenu.PopupMenuItem('', {reactive: false});
        header.add_style_class_name('mw-header-item');
        const headerBox = new St.BoxLayout({
            vertical: true,
            style_class: 'mw-header-box',
        });
        if (status.hijri_date) {
            const hijriLabel = new St.Label({
                text: status.hijri_date,
                style_class: 'mw-popup-hijri',
            });
            headerBox.add_child(hijriLabel);
        }
        const locLabel = new St.Label({
            text: status.location || 'Lokasi tidak diketahui',
            style_class: 'mw-popup-location',
        });
        const cdText = status.countdown
            ? `Menuju ${status.next_name} · ${status.countdown}`
            : `Menuju ${status.next_name}`;
        const cdLabel = new St.Label({
            text: cdText,
            style_class: 'mw-popup-countdown',
        });
        headerBox.add_child(locLabel);
        headerBox.add_child(cdLabel);
        if (status.today_events.length > 0) {
            const evLabel = new St.Label({
                text: `• ${status.today_events.slice(0, 3).join(' · ')}`,
                style_class: 'mw-popup-event',
            });
            headerBox.add_child(evLabel);
        }
        header.add_child(headerBox);
        this.menu.addMenuItem(header);

        this.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());

        // ── Baris jadwal: ikon + nama + jam ────────────────────────
        for (const row of status.all_times) {
            const item = new PopupMenu.PopupMenuItem('', {
                reactive: false,
                style_class: 'mw-schedule-item',
            });
            const box = new St.BoxLayout({
                x_expand: true,
                style_class: 'mw-schedule-row',
            });

            let icon = null;
            try {
                icon = new St.Icon({
                    gicon: this._giconFor(row.name),
                    icon_size: 16,
                    y_align: Clutter.ActorAlign.CENTER,
                    style_class: 'mw-row-icon',
                });
            } catch (e) {
                logError(e, 'muslim-widget: gagal memuat ikon baris');
            }

            const muted = row.wajib === false && !row.is_next;
            let nameClass = 'mw-row-name';
            let timeClass = 'mw-row-time';
            if (row.is_next) {
                nameClass += ' mw-row-next';
                timeClass += ' mw-row-next';
            } else if (muted) {
                nameClass += ' mw-row-muted';
                timeClass += ' mw-row-muted';
            }

            const nameLabel = new St.Label({
                text: row.name,
                x_expand: true,
                y_align: Clutter.ActorAlign.CENTER,
                style_class: nameClass,
            });
            const timeLabel = new St.Label({
                text: row.time,
                x_align: Clutter.ActorAlign.END,
                y_align: Clutter.ActorAlign.CENTER,
                style_class: timeClass,
            });
            if (icon)
                box.add_child(icon);
            box.add_child(nameLabel);
            box.add_child(timeLabel);
            item.add_child(box);
            this.menu.addMenuItem(item);
        }

        this.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        this._addActions();
    }

    _spawn(args) {
        try {
            GLib.spawn_command_line_async(`"${WIDGET_BIN}" ${args}`);
        } catch (e) {
            logError(e, 'muslim-widget: gagal menjalankan aksi');
        }
    }

    _addActions() {
        const settingsItem = new PopupMenu.PopupMenuItem('Pengaturan');
        settingsItem.connect('activate', () => {
            this.menu.close();
            this._spawn('--settings');
        });
        this.menu.addMenuItem(settingsItem);

        const refreshItem = new PopupMenu.PopupMenuItem('Perbarui Lokasi');
        refreshItem.connect('activate', () => {
            this.menu.close();
            this._spawn('--refresh-location');
        });
        this.menu.addMenuItem(refreshItem);
    }

    destroy() {
        if (this._refreshId) {
            GLib.source_remove(this._refreshId);
            this._refreshId = 0;
        }
        if (this._timeoutId) {
            GLib.source_remove(this._timeoutId);
            this._timeoutId = 0;
        }
        if (this._monitorId && this._monitor) {
            this._monitor.disconnect(this._monitorId);
            this._monitorId = 0;
        }
        if (this._monitor) {
            this._monitor.cancel();
            this._monitor = null;
        }
        if (this._openStateId) {
            this.menu.disconnect(this._openStateId);
            this._openStateId = 0;
        }
        this._status = null;
        super.destroy();
    }
}

export default class MuslimWidgetExtension extends Extension {
    enable() {
        const iconsDir = this.dir.resolve_relative_path('icons').get_path();
        this._indicator = new MuslimIndicator(iconsDir);
        Main.panel.addToStatusArea(this.uuid, this._indicator, 0, 'right');
    }

    disable() {
        if (this._indicator) {
            this._indicator.destroy();
            this._indicator = null;
        }
    }
}
