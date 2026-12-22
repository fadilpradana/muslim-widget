//! Operasi X11 langsung via `x11rb` + helper XID dari `gdk4-x11`.
//!
//! Dipakai untuk:
//! - Menandai widget sebagai `BELOW + STICKY + SKIP_TASKBAR + SKIP_PAGER`
//!   melalui pesan EWMH `_NET_WM_STATE` ke window manager.
//! - Memindahkan jendela (posisi preset & drag) lewat `configure_window`.
//! - Membaca workarea (`_NET_WORKAREA`), posisi pointer (deteksi tombol Alt),
//!   ukuran & posisi jendela.

use gtk4 as gtk;
use gtk::prelude::*;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, KeyButMask, Window,
};

/// Area kerja yang dapat dipakai widget (di luar top bar / dock).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkArea {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Ambil XID X11 dari `gtk::Window` (hanya tersedia pada backend X11).
pub fn gtk_window_xid<W: IsA<gtk::Window>>(window: &W) -> Option<u32> {
    let window = window.upcast_ref::<gtk::Window>();
    let surface = window.surface()?;
    let x11_surface = surface.downcast::<gdk4_x11::X11Surface>().ok()?;
    Some(x11_surface.xid() as u32)
}

fn connect() -> Option<(x11rb::rust_connection::RustConnection, usize)> {
    x11rb::connect(None).ok()
}

/// Antarmuka X11: menambahkan state EWMH ke jendela widget.
///
/// Mengirim dua ClientMessage `_NET_WM_STATE` (action=1/_NET_WM_STATE_ADD):
/// 1. `_NET_WM_STATE_BELOW` + `_NET_WM_STATE_STICKY`
/// 2. `_NET_WM_STATE_SKIP_TASKBAR` + `_NET_WM_STATE_SKIP_PAGER`
///
/// Sengaja tidak memakai `_NET_WM_WINDOW_TYPE_DESKTOP` agar widget tidak
/// tertutup ikon desktop GNOME/DING.
pub fn set_widget_states(xid: u32) -> Result<(), String> {
    let (conn, screen_num) = connect().ok_or("gagal konek ke X11")?;
    let root = conn.setup().roots[screen_num].root;

    let intern = |name: &str| -> Result<Atom, String> {
        conn.intern_atom(false, name.as_bytes())
            .map_err(|e| e.to_string())?
            .reply()
            .map(|r| r.atom)
            .map_err(|e| e.to_string())
    };

    let state_atom = intern("_NET_WM_STATE")?;
    let below = intern("_NET_WM_STATE_BELOW")?;
    let sticky = intern("_NET_WM_STATE_STICKY")?;
    let skip_taskbar = intern("_NET_WM_STATE_SKIP_TASKBAR")?;
    let skip_pager = intern("_NET_WM_STATE_SKIP_PAGER")?;

    let send = |a: Atom, b: Atom| -> Result<(), String> {
        // data: action(1=ADD), atom1, atom2, source(1=normal app), 0
        let data = [1u32, a, b, 1, 0];
        let event = ClientMessageEvent::new(32, xid as Window, state_atom, data);
        conn.send_event(
            false,
            root as Window,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            event,
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    };

    send(below, sticky)?;
    send(skip_taskbar, skip_pager)?;
    conn.flush().map_err(|e| e.to_string())?;
    let _ = conn.get_input_focus().map(|c| c.reply());
    Ok(())
}

/// Pastikan keempat state penting melekat pada jendela. Bila window manager
/// (atau aktifasi jendela) menghapus salah satunya, state dikirim ulang.
/// Mengembalikan `true` bila ada state yang perlu ditambahkan.
pub fn ensure_widget_states(xid: u32) -> Result<bool, String> {
    let (conn, screen_num) = connect().ok_or("gagal konek ke X11")?;
    let root = conn.setup().roots[screen_num].root;

    let intern = |name: &str| -> Result<Atom, String> {
        conn.intern_atom(false, name.as_bytes())
            .map_err(|e| e.to_string())?
            .reply()
            .map(|r| r.atom)
            .map_err(|e| e.to_string())
    };
    let state_atom = intern("_NET_WM_STATE")?;
    let below = intern("_NET_WM_STATE_BELOW")?;
    let sticky = intern("_NET_WM_STATE_STICKY")?;
    let skip_taskbar = intern("_NET_WM_STATE_SKIP_TASKBAR")?;
    let skip_pager = intern("_NET_WM_STATE_SKIP_PAGER")?;

    let reply = conn
        .get_property(false, xid as Window, state_atom, AtomEnum::ATOM, 0, 64)
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?;
    let current: Vec<Atom> = reply.value32().map(|it| it.collect()).unwrap_or_default();

    let wanted = [below, sticky, skip_taskbar, skip_pager];
    let missing: Vec<Atom> = wanted
        .into_iter()
        .filter(|a| !current.contains(a))
        .collect();
    if missing.is_empty() {
        return Ok(false);
    }

    for pair in missing.chunks(2) {
        let second = pair.get(1).copied().unwrap_or(0);
        let data = [1u32, pair[0], second, 1, 0];
        let event = ClientMessageEvent::new(32, xid as Window, state_atom, data);
        conn.send_event(
            false,
            root as Window,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            event,
        )
        .map_err(|e| e.to_string())?;
    }
    conn.flush().map_err(|e| e.to_string())?;
    let _ = conn.get_input_focus().map(|c| c.reply());
    Ok(true)
}

/// Pindahkan jendela ke koordinat root absolut (x, y) memakai pesan EWMH
/// `_NET_MOVERESIZE_WINDOW` (cara yang sama dengan `wmctrl -e`). Ini lebih
/// andal daripada `ConfigureWindow` mentah untuk jendela yang dikelola WM.
pub fn move_window(xid: u32, x: i32, y: i32) -> Result<(), String> {
    let (conn, screen_num) = connect().ok_or("gagal konek ke X11")?;
    let root = conn.setup().roots[screen_num].root;
    let atom = conn
        .intern_atom(false, b"_NET_MOVERESIZE_WINDOW")
        .map_err(|e| e.to_string())?
        .reply()
        .map(|r| r.atom)
        .map_err(|e| e.to_string())?;

    // Sertakan ukuran saat ini + flag W/H: Mutter mensyaratkan geometri
    // lengkap agar pesan _NET_MOVERESIZE_WINDOW dihormati (seperti wmctrl -e).
    let (w, h) = window_size(xid).unwrap_or((0, 0));
    // data[0]: gravity (0 = pakai gravity saat ini) | flag X (bit 8) |
    // flag Y (bit 9) | flag W (bit 10) | flag H (bit 11) |
    // source indication 1 = aplikasi normal (bit 12).
    let flags: u32 = (1 << 8) | (1 << 9) | (1 << 10) | (1 << 11) | (1 << 12);
    let data = [flags, x as u32, y as u32, w.max(0) as u32, h.max(0) as u32];
    let event = ClientMessageEvent::new(32, xid as Window, atom, data);
    conn.send_event(
        false,
        root as Window,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        event,
    )
    .map_err(|e| e.to_string())?;
    conn.flush().map_err(|e| e.to_string())?;
    // Roundtrip kecil agar pesan benar-benar terkirim & diproses sebelum
    // koneksi ditutup.
    let _ = conn.get_input_focus().map(|c| c.reply());
    Ok(())
}

/// Ukuran jendela dalam piksel (lebar, tinggi).
pub fn window_size(xid: u32) -> Option<(i32, i32)> {
    let (conn, _) = connect()?;
    let geo = conn.get_geometry(xid as Window).ok()?.reply().ok()?;
    Some((geo.width as i32, geo.height as i32))
}

/// Posisi kiri-atas jendela relatif terhadap root (koordinat absolut).
pub fn window_position(xid: u32) -> Option<(i32, i32)> {
    let (conn, screen_num) = connect()?;
    let root = conn.setup().roots[screen_num].root;
    let reply = conn
        .translate_coordinates(xid as Window, root, 0, 0)
        .ok()?
        .reply()
        .ok()?;
    Some((reply.dst_x as i32, reply.dst_y as i32))
}

/// Posisi pointer saat ini di koordinat root + status tombol Alt (Mod1).
pub fn pointer() -> Option<(i16, i16, bool)> {
    let (conn, screen_num) = connect()?;
    let root = conn.setup().roots[screen_num].root;
    let reply = conn.query_pointer(root).ok()?.reply().ok()?;
    let alt = reply.mask.contains(KeyButMask::MOD1);
    Some((reply.root_x, reply.root_y, alt))
}

/// Apakah tombol Alt (Mod1) sedang ditahan?
pub fn alt_pressed() -> bool {
    pointer().map(|(_, _, alt)| alt).unwrap_or(false)
}

/// Baca `_NET_WORKAREA` untuk desktop aktif; fallback ke geometri layar.
pub fn workarea() -> Option<WorkArea> {
    let (conn, screen_num) = connect()?;
    let screen = &conn.setup().roots[screen_num];
    let root = screen.root;

    let atom_workarea = conn
        .intern_atom(false, b"_NET_WORKAREA")
        .ok()?
        .reply()
        .ok()?
        .atom;
    let atom_current = conn
        .intern_atom(false, b"_NET_CURRENT_DESKTOP")
        .ok()?
        .reply()
        .ok()?
        .atom;

    let desktop = conn
        .get_property(false, root, atom_current, AtomEnum::CARDINAL, 0, 1)
        .ok()?
        .reply()
        .ok()
        .and_then(|r| r.value32().and_then(|mut it| it.next()))
        .unwrap_or(0) as usize;

    let wa_reply = conn
        .get_property(false, root, atom_workarea, AtomEnum::CARDINAL, 0, 64)
        .ok()?
        .reply()
        .ok()?;
    let values: Vec<u32> = wa_reply
        .value32()
        .map(|it| it.collect())
        .unwrap_or_default();
    let idx = desktop * 4;
    if values.len() >= idx + 4 {
        let w = values[idx + 2] as i32;
        let h = values[idx + 3] as i32;
        if w > 0 && h > 0 {
            return Some(WorkArea {
                x: values[idx] as i32,
                y: values[idx + 1] as i32,
                w,
                h,
            });
        }
    }

    // Fallback: seluruh layar.
    Some(WorkArea {
        x: 0,
        y: 0,
        w: screen.width_in_pixels as i32,
        h: screen.height_in_pixels as i32,
    })
}
