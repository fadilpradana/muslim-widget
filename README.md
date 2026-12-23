# 🕌 Muslim Widget

**Widget jadwal salat desktop Linux + indikator top bar GNOME + kalender Hijriah/Masehi + notifikasi adzan — dengan hisab offline metode Kemenag RI.**

Dibuat untuk Zorin OS 18.2 (`zorin:GNOME`, sesi **X11**) dan GNOME Shell 46. Ditulis dengan **Rust + GTK4** sebagai aplikasi desktop native yang ringan, cepat, dan berjalan penuh secara offline (kecuali saat sinkronisasi lokasi IP atau Google Calendar).

<p align="center">
  <img src="docs/widget.png" alt="Tampilan widget Muslim Widget" width="320" />
  &nbsp;&nbsp;
  <img src="docs/settings-kalender.png" alt="Pengaturan Muslim Widget tab Kalender" width="420" />
</p>

<p align="center">
  <a href="https://github.com/fadilpradana/muslim-widget"><img alt="GitHub repo" src="https://img.shields.io/badge/GitHub-fadilpradana%2Fmuslim--widget-181717?logo=github"></a>
  <img alt="Rust" src="https://img.shields.io/badge/Rust-82%25%20kode-b7410e?logo=rust">
  <img alt="GTK4" src="https://img.shields.io/badge/GTK-4.14-4a86cf?logo=gtk">
  <img alt="GNOME Shell" src="https://img.shields.io/badge/GNOME%20Shell-46-4a86cf?logo=gnome">
  <img alt="License" src="https://img.shields.io/badge/License-MIT-green">
</p>

---

## ✨ Fitur Utama

- 🕌 **Jadwal salat 8 baris** — Imsak, Subuh, Terbit, Syuruq, Dzuhur, Ashar, Maghrib, Isya (Imsak/Terbit/Syuruq dapat disembunyikan).
- 🧮 **Hisab offline Kemenag RI** — Subuh −20°, Isya −18°, Ashar Syafi'i/Hanafi, ihtiyat ±2 menit, Imsak 10 menit sebelum Subuh, refraksi 0,833° + dip elevasi untuk Terbit/Maghrib, Syuruq 15 menit setelah Terbit.
- 🗓️ **Kalender Hijriah + Masehi satu bulan** — tanggal Hijriah dihitung offline (algoritma Kuwaiti/Tabular Islamic) dengan koreksi hari `-2..+2`; setiap sel menampilkan tanggal Masehi dan Hijriah, tanggal hari ini disorot.
- 🎉 **Hari libur nasional Indonesia** — diambil dari kalender publik Google *Hari libur di Indonesia* + cadangan offline 2025–2027, ditandai titik kuning di kalender dan daftar agenda di bawah kalender.
- 📅 **Google Calendar / Gmail (iCal/ICS)** — hubungkan URL rahasia iCal Google Calendar Anda; event ditandai titik biru dan tampil di agenda. Mendukung `https://`, `webcal://`, ICS publik, event seharian, dan RRULE dasar (harian/mingguan/bulanan/tahunan). Cache offline di `~/.cache/muslim_widget_events.json`, sinkron otomatis tiap 6 jam.
- 🖥️ **Widget desktop X11 sejati** — tanpa bingkai/tombol `×`/`↻`; `_NET_WM_STATE_BELOW + STICKY + SKIP_TASKBAR + SKIP_PAGER`, nomor desktop `4294967295`; bisa digeser dengan **Alt + drag** atau **Mode Geser** (menu klik kanan), posisi tersimpan di konfigurasi.
- 📍 **7 posisi preset** — Kanan Atas, Kiri Atas, Kanan Tengah, Tengah, Kiri Tengah, Kanan Bawah, Kiri Bawah, plus margin X/Y dan tombol Reset Posisi.
- 🔔 **Notifikasi desktop** — pengingat sebelum adzan (default 10 menit) dan tepat waktu untuk 5 salat wajib; deduplikasi persisten per `tanggal + nama_salat + jenis`; toleransi ≤60 detik agar notifikasi terlewat saat tidur tidak ditembakkan bertubi-tubi setelah bangun.
- 📊 **Indikator top bar GNOME** — mis. `Dzuhur 12:04` + ikon; dropdown berisi tanggal Hijriah, lokasi, event hari ini, jadwal lengkap dengan ikon, tombol **Pengaturan** dan **Perbarui Lokasi**; dibaca real-time via `Gio.FileMonitor`.
- ⚙️ **Pengaturan 7 tab dengan live preview & auto-save** — Umum, Hisab, Lokasi, Notifikasi, Kalender, Tampilan, Posisi Widget.
- 🎨 **Kustomisasi tampilan** — opasitas background widget, opasitas panel dropdown top bar, warna background/teks/aksen, border radius, padding, skala font, format jam (`17.40` / `17:40`), tampilkan/sembunyikan judul, Hijriah, kalender, dan countdown.
- ⚡ **Startup cepat & single-instance** — autostart langsung tanpa jeda, render awal tanpa request jaringan (lokasi memakai cache/fallback, fetch berjalan di background thread); `--settings` membuka Pengaturan tanpa mematikan widget.
- 🔕 **Mode latar** — widget bisa disembunyikan dari desktop; top bar, notifikasi, dan Pengaturan tetap berjalan.

---

## 📊 Komposisi Bahasa

Dihitung dari baris & byte file kode aplikasi di repositori (tidak termasuk `Cargo.lock`, README, lisensi, dan screenshot):

| Bahasa | Baris | Byte | % Byte | % Baris |
|---|---:|---:|---:|---:|
| **Rust** (`src/*.rs`) | 6.171 | 215.538 | **82,1%** | **79,9%** |
| SVG (ikon lokal) | 344 | 16.844 | 6,4% | 4,5% |
| JavaScript (ekstensi GNOME) | 382 | 13.217 | 5,0% | 4,9% |
| JSON (data hari libur & metadata) | 445 | 8.360 | 3,2% | 5,8% |
| CSS (tema widget & ekstensi) | 365 | 7.983 | 3,0% | 4,7% |
| TOML (`Cargo.toml`) | 19 | 511 | 0,2% | 0,2% |

> Jika `Cargo.lock` (1.982 baris, 49.323 byte) ikut dihitung, porsi Rust menjadi **69,1% byte / 63,6% baris** dan `Cargo.lock` 15,8% byte. GitHub Linguist umumnya mengecualikan lockfile dari statistik bahasa.
>
> **Bilah bahasa GitHub** hanya menghitung Rust, JavaScript, dan CSS (SVG/JSON/TOML tidak masuk hitungan Linguist): **Rust ±91,0%**, JavaScript ±5,6%, CSS ±3,4%.

---

## 🧰 Prasyarat

- **Zorin OS 18.2** (atau Ubuntu/Debian dengan GTK 4.14) — sesi **X11** (`echo $XDG_SESSION_TYPE` → `x11`).
- **GNOME Shell 46** untuk ekstensi top bar.
- **Rust** (stable) & Cargo.
- Dependensi build:
  ```bash
  sudo apt install build-essential pkg-config libgtk-4-dev libx11-dev libdbus-1-dev
  ```
- `notify-send` (paket `libnotify-bin`) sebagai fallback notifikasi.
- Internet **opsional** — hanya untuk deteksi lokasi IP (ip-api.com) dan sinkronisasi hari libur/Google Calendar.

---

## 🚀 Build & Instalasi

```bash
git clone https://github.com/fadilpradana/muslim-widget.git
cd muslim-widget

# Build release
cargo build --release
cargo test --release      # 48 test lulus (+ 1 uji jaringan opsional)

# 1) Pasang binary
install -m 0755 target/release/muslim-widget "$HOME/.local/bin/muslim-widget"

# 2) Pasang ikon aplikasi
mkdir -p "$HOME/.local/share/icons/hicolor/scalable/apps"
cp assets/icons/subuh.svg "$HOME/.local/share/icons/hicolor/scalable/apps/muslim-widget.svg"

# 3) Pasang launcher menu (membuka jendela Pengaturan)
cat > "$HOME/.local/share/applications/muslim-widget.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Version=1.0
Name=Muslim Widget
GenericName=Pengaturan Widget Jadwal Salat
Comment=Widget jadwal salat, kalender Hijriah, notifikasi, dan indikator top bar GNOME
Exec=$HOME/.local/bin/muslim-widget --settings
Icon=muslim-widget
Terminal=false
StartupNotify=false
StartupWMClass=com.muslimwidget.desktop
X-GNOME-UsesNotifications=true
Categories=Utility;Clock;
DESKTOP

# 4) Autostart cepat saat login (tanpa delay)
cat > "$HOME/.config/autostart/muslim-widget.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Version=1.0
Name=Muslim Widget
Comment=Widget desktop jadwal salat + indikator top bar GNOME
Exec=$HOME/.local/bin/muslim-widget
Icon=muslim-widget
Terminal=false
StartupNotify=false
X-GNOME-Autostart-enabled=true
X-GNOME-Autostart-Delay=0
Categories=Utility;Clock;
DESKTOP

# 5) Pasang ekstensi top bar GNOME Shell 46
EXT="$HOME/.local/share/gnome-shell/extensions/muslim-widget@local"
mkdir -p "$EXT"
cp -a extension/. "$EXT/"
gnome-extensions enable muslim-widget@local 2>/dev/null || true

# 6) Jalankan sekarang
nohup "$HOME/.local/bin/muslim-widget" >/dev/null 2>&1 &
```

> **Memuat ekstensi:** jika ekstensi belum muncul di top bar, logout lalu login kembali — atau pada sesi X11 tekan `Alt+F2`, ketik `r`, lalu `Enter` untuk memuat ulang GNOME Shell. Pastikan ekstensi `muslim-widget@local` aktif di *Extensions*.
>
> Autostart sengaja memanggil binary langsung dengan `X-GNOME-Autostart-Delay=0` agar widget tampil bersamaan dengan panel GNOME, tanpa menunggu wrapper/systemd. Jika Anda lebih suka `systemd --user`, buat unit dengan `ExecStart=$HOME/.local/bin/muslim-widget` dan `After=graphical-session.target`; jangan aktifkan keduanya bersamaan agar tidak ada proses ganda.

---

## 🖱️ Cara Pakai

| Aksi | Cara |
|---|---|
| Buka Pengaturan | Klik menu **Muslim Widget** di menu aplikasi, klik **Pengaturan** di dropdown top bar, atau klik kanan widget → **Pengaturan...** |
| Geser widget | **Alt + drag** pada widget, atau klik kanan → **Mode Geser** lalu drag biasa |
| Reset posisi | Klik kanan widget → **Reset Posisi**, atau **Pengaturan → Posisi Widget → Reset Posisi** |
| Sembunyikan widget desktop | **Pengaturan → Posisi Widget → Tampilkan widget di desktop** (top bar & notifikasi tetap berjalan) |
| Perbarui lokasi | Klik kanan widget → **Perbarui Lokasi**, atau tombol **Refresh Lokasi Sekarang** / **Perbarui Lokasi** di top bar |
| Tes notifikasi | **Pengaturan → Notifikasi → Tes Notifikasi**, atau `muslim-widget --test-notification` |
| Buka Pengaturan dari terminal | `muslim-widget --settings` |
| Perbarui lokasi dari terminal | `muslim-widget --refresh-location` |
| Keluar total | Klik kanan widget → **Keluar** |

Argumen CLI:

```text
muslim-widget                     # widget desktop + layanan latar (single-instance)
muslim-widget --settings          # buka jendela Pengaturan (live preview)
muslim-widget --refresh-location  # paksa perbarui lokasi otomatis di latar
muslim-widget --test-notification # kirim satu notifikasi uji
```

---

## ⚙️ Pengaturan (7 Tab)

1. **Umum** — tampilkan/sembunyikan judul widget (`Jadwal Salat`), tanggal Hijriah, kalender bulanan, hitung mundur sholat berikutnya, baris Imsak/Terbit/Syuruq; koreksi hari Hijriah `-2..+2`; format jam top bar (`17.40` vs `17:40`).
2. **Hisab** — default **Kemenag RI**, mazhab Ashar (`Syafi'i` / `Hanafi`), koreksi menit manual per waktu (`-15..+15`), sudut Subuh/Isya lanjutan, tombol **Reset ke Default Kemenag**.
3. **Lokasi** — `Manual` (nama lokasi, lintang, bujur, elevasi) atau `Otomatis (IP Geolocation)` + tombol **Refresh Lokasi Sekarang**.
4. **Notifikasi** — pengingat sebelum adzan (default 10 menit), notifikasi tepat waktu, tombol **Tes Notifikasi**.
5. **Kalender** — hari libur nasional Indonesia, daftar agenda, URL iCal/ICS Google Calendar (Gmail), toggle sinkronisasi, tombol **Sinkronkan Sekarang**.
6. **Tampilan** — opasitas background widget (0–100%), opasitas panel top bar/dropdown (0–100%), color picker background/teks/aksen, border radius, padding, skala font.
7. **Posisi Widget** — 7 posisi preset (Kanan/Kiri Atas, Kanan Tengah, Tengah, Kiri Tengah, Kanan/Kiri Bawah), margin X/Y, tombol **Reset Posisi**.

Semua perubahan langsung diterapkan (*live preview*) dan otomatis tersimpan ke:

```text
~/.config/muslim-widget/config.json
```

Menutup jendela Pengaturan (`×`) **tidak** mematikan widget maupun indikator top bar.

---

## 📅 Hari Libur & Google Calendar (Gmail)

### Hari libur nasional
Aktif secara default. Sumber:
- Kalender publik Google **“Hari libur di Indonesia”** (`id.indonesian#holiday@group.v.calendar.google.com`).
- Cadangan offline bawaan 2025–2027 di `assets/holidays_id.json`.

Hari libur ditandai **titik kuning** di kalender; agenda mulai hari ini sampai akhir bulan tampil di bawah kalender (maks. 5 item terdekat). Data di-cache ke `~/.cache/muslim_widget_events.json` dan disinkronkan ulang tiap 6 jam.

### Menghubungkan Google Calendar / Gmail
Aplikasi memakai **URL rahasia iCal** Google Calendar (tanpa login OAuth langsung):

1. Buka [calendar.google.com](https://calendar.google.com) di browser.
2. Klik ikon gerigi **Setelan**.
3. Pilih kalender Anda di panel kiri (mis. kalender Gmail utama).
4. Gulir ke bagian **Integrasikan kalender**.
5. Salin **Alamat rahasia dalam format iCal** (`https://calendar.google.com/calendar/ical/.../private-.../basic.ics`).
6. Buka **Pengaturan → Kalender** di Muslim Widget.
7. Tempel URL di kolom **URL iCal/ICS Google Calendar (Gmail)**.
8. Aktifkan **Sinkronkan Google Calendar (Gmail)** lalu klik **Sinkronkan Sekarang**.

Event Gmail ditandai **titik biru** dan ikut tampil di agenda. Hover/tooltip tanggal menampilkan nama event. URL `webcal://` otomatis diubah ke `https://`; ICS publik lain juga didukung. Data terakhir tetap dipakai saat offline.

> **Privasi:** URL rahasia iCal hanya disimpan di konfigurasi lokal Anda (`~/.config/muslim-widget/config.json`) dan tidak pernah dikirim ke server selain Google Calendar.

---

## 🕌 Metode Hisab & Validasi

Mesin hisab sepenuhnya offline di `src/hisab.rs`:

- **Julian Day** + posisi matahari (deklinasi & equation of time) algoritma Jean Meeus.
- **Imsak** = Subuh − 10 menit.
- **Subuh** = matahari −20° di bawah ufuk + ihtiyat 2 menit.
- **Terbit** = matahari terbit dengan refraksi 0,833° + dip `0,0347 × √elevasi` − ihtiyat 2 menit.
- **Syuruq** = Terbit + 15 menit (matahari terbit penuh).
- **Dzuhur** = transit meridian (zawal) + ihtiyat 2 menit.
- **Ashar** = bayangan = tinggi benda + bayangan Dzuhur (Syafi'i) atau 2× (Hanafi) + ihtiyat 2 menit.
- **Maghrib** = matahari terbenam (refraksi 0,833° + dip) + ihtiyat 2 menit.
- **Isya** = matahari −18° di bawah ufuk + ihtiyat 2 menit.

Divalidasi terhadap referensi Kemenag RI (Aladhan method 20, tanpa ihtiyat/dip) untuk:

| Lokasi | Tanggal | Hasil Muslim Widget |
|---|---|---|
| Baturaja Timur, OKU (`-4.12, 104.17, 50 m`) | 22 Des 2026 | Imsak 04.18 · Subuh 04.28 · Terbit 05.48 · Syuruq 06.03 · Dzuhur 12.04 · Ashar 15.31 · Maghrib 18.16 · Isya 19.30 |
| Jakarta (`-6.2088, 106.8456, 10 m`) | 21 Jun 2026 | Imsak 04.30 · Subuh 04.40 · Terbit 05.59 · Dzuhur 11.56 · Ashar 15.18 · Maghrib 17.50 · Isya 19.04 |

**Kalender Hijriah:** `src/hijri.rs` memakai algoritma Kuwaiti/Tabular Islamic (offline). Tanggal tabular dapat berbeda ±1 hari dari hasil rukyat/hisab pemerintah — gunakan **Koreksi hari Hijriah** `-2..+2` di **Pengaturan → Umum**.

> Jadwal ini untuk referensi pribadi. Untuk kepastian ibadah, tetap rujuk jadwal resmi Kemenag RI / Bimas Islam setempat.

---

## 🔔 Notifikasi & Tidur/Bangun

- Notifikasi dikirim dengan appname **“Muslim Widget”** melalui `notify-rust`, dengan fallback `notify-send`.
- Deduplikasi persisten di `~/.cache/muslim_widget_notif.json` dengan kunci `tanggal|nama_salat|jenis` (`before` / `at`).
- Jendela pengiriman sempit: pengingat sebelum hanya dikirim dalam 60 detik setelah momen `T − menit`; notifikasi tepat waktu hanya dalam `0..=60` detik setelah jadwal. Saat laptop bangun dari tidur, notifikasi yang terlewat tidak akan ditembakkan bertubi-tubi.
- Jika banner tidak muncul saat tes: pastikan **Jangan Ganggu (Do Not Disturb)** tidak aktif di menu cepat GNOME, layar tidak terkunci, dan tidak ada aplikasi layar penuh yang menahan banner.

---

## 🗂️ Struktur Proyek

```text
muslim-widget/
├── src/
│   ├── main.rs       # entry point, widget X11, tick, integrasi event/notifikasi
│   ├── config.rs     # skema config, posisi widget, offset, kategori
│   ├── hisab.rs      # mesin hisab Kemenag RI offline
│   ├── hijri.rs      # kalender Hijriah Kuwaiti + helper kalender bulanan
│   ├── events.rs     # parser ICS/iCal, hari libur, Google Calendar, cache
│   ├── icons.rs      # render ikon SVG lokal menjadi tekstur GDK
│   ├── location.rs   # IP geolocation (cache 1 jam + fallback offline)
│   ├── notify.rs     # notifikasi + deduplikasi persisten + toleransi tidur
│   ├── settings.rs   # jendela Pengaturan 7 tab (GTK4)
│   ├── status.rs     # file status JSON untuk ekstensi top bar
│   ├── theme.rs      # tema CSS dinamis dari config
│   └── x11.rs        # properti & pemindahan window X11 (x11rb)
├── assets/
│   ├── icons/*.svg      # ikon colorful tiap waktu salat
│   └── holidays_id.json # cadangan hari libur 2025–2027
├── extension/           # ekstensi GNOME Shell 46 (muslim-widget@local)
│   ├── extension.js
│   ├── metadata.json
│   ├── stylesheet.css
│   └── icons/*.svg
├── docs/                # screenshot README
├── style.css
├── Cargo.toml
├── LICENSE
└── README.md
```

File runtime:

| Path | Isi |
|---|---|
| `~/.config/muslim-widget/config.json` | Semua preferensi pengguna |
| `~/.cache/muslim_widget_status.json` | Status untuk ekstensi top bar |
| `~/.cache/muslim_widget_events.json` | Cache hari libur & event Google Calendar |
| `~/.cache/muslim_widget_notif.json` | Deduplikasi notifikasi |
| `~/.cache/muslim_widget_loc.json` | Cache lokasi IP |

---

## ❓ Troubleshooting

- **Widget tidak muncul / tidak ada di desktop** — cek `pgrep -ax muslim-widget`; pastikan sesi X11 (`echo $XDG_SESSION_TYPE`), lalu jalankan `muslim-widget` dari terminal. Jika opsi *Tampilkan widget di desktop* mati, aktifkan di **Pengaturan → Posisi Widget**.
- **Ekstensi top bar belum muncul** — pastikan folder `~/.local/share/gnome-shell/extensions/muslim-widget@local` berisi `metadata.json`, `extension.js`, `stylesheet.css`, `icons/`; lalu logout/login atau `Alt+F2` → `r` → `Enter`.
- **Top bar tidak berubah** — ekstensi membaca `~/.cache/muslim_widget_status.json`; pastikan widget berjalan dan file tersebut ter-update.
- **Lokasi meleset** — IP ISP sering terbaca di ibu kota provinsi; gunakan mode **Manual** di **Pengaturan → Lokasi**.
- **Notifikasi tidak berbunyi** — matikan **Jangan Ganggu**, pastikan layar tidak terkunci, lalu uji lewat **Pengaturan → Notifikasi → Tes Notifikasi**.
- **Tanggal Hijriah beda 1 hari** — sesuaikan **Koreksi hari Hijriah** di **Pengaturan → Umum**.
- **Google Calendar gagal sinkron** — pastikan URL rahasia iCal disalin lengkap dan kalender tidak dihapus; cek pesan status di **Pengaturan → Kalender**.

---

## 🤝 Kontribusi & Lisensi

- Lisensi: [MIT](LICENSE) — bebas digunakan, dimodifikasi, dan dibagikan dengan tetap menyertakan hak cipta.
- Kontribusi, issue, dan pull request sangat diterima di [github.com/fadilpradana/muslim-widget](https://github.com/fadilpradana/muslim-widget).

## 📬 Kontak

Dibuat dan dibagikan semoga bermanfaat. **Jika ada kesalahan, kekurangan, atau hal yang kurang pas, mohon maaf sebesar-besarnya** — silakan hubungi saya untuk masukan/perbaikan:

- GitHub: [@fadilpradana](https://github.com/fadilpradana)
- Instagram: [@abincokerz09](https://instagram.com/abincokerz09)
