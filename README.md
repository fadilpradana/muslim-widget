# 🕌 Muslim Widget

**Widget jadwal salat desktop untuk Linux, Windows, dan macOS + indikator top bar GNOME + kalender Hijriah/Masehi + notifikasi adzan — dengan hisab offline metode Kemenag RI.**

Dikembangkan di Zorin OS 18.2 (`zorin:GNOME`, sesi **X11**) dengan GNOME Shell 46. Ditulis dengan **Rust + GTK4** sebagai aplikasi desktop native yang ringan, cepat, dan berjalan penuh secara offline (kecuali saat sinkronisasi lokasi IP atau Google Calendar). Tampilan dan fitur widget, Pengaturan 7 tab, kalender, serta notifikasi sama di ketiga sistem operasi.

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
- 🖥️ **Widget desktop lintas platform** — tanpa bingkai/tombol `×`/`↻`, selalu berada di dasar z-order dan tidak muncul di taskbar/Alt+Tab:
  - **Linux/X11**: `_NET_WM_STATE_BELOW + STICKY + SKIP_TASKBAR + SKIP_PAGER`, nomor desktop `4294967295`.
  - **Windows**: Win32 `WS_EX_TOOLWINDOW` + `HWND_BOTTOM`.
  - **macOS**: AppKit desktop window level (`kCGDesktopWindowLevel`) + tampil di semua Space.
  - Bisa digeser dengan **Alt + drag** atau **Mode Geser** (menu klik kanan), posisi tersimpan di konfigurasi.
- 📍 **7 posisi preset** — Kanan Atas, Kiri Atas, Kanan Tengah, Tengah, Kiri Tengah, Kanan Bawah, Kiri Bawah, plus margin X/Y dan tombol Reset Posisi.
- 🔔 **Notifikasi desktop** — pengingat sebelum adzan (default 10 menit) dan tepat waktu untuk 5 salat wajib; deduplikasi persisten per `tanggal + nama_salat + jenis`; toleransi ≤60 detik agar notifikasi terlewat saat tidur tidak ditembakkan bertubi-tubi setelah bangun.
- 📊 **Indikator top bar GNOME** *(khusus Linux/GNOME)* — mis. `Dzuhur 12:04` + ikon; dropdown berisi tanggal Hijriah, lokasi, event hari ini, jadwal lengkap dengan ikon, tombol **Pengaturan** dan **Perbarui Lokasi**; dibaca real-time via `Gio.FileMonitor`. Di Windows/macOS, widget desktop, Pengaturan, notifikasi, dan kalender tetap berfungsi penuh.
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

## 🌍 Dukungan Platform

| Platform | Widget desktop | Pengaturan 7 tab | Notifikasi | Kalender & Google Calendar | Top bar GNOME |
|---|:---:|:---:|:---:|:---:|:---:|
| **Linux** (X11 / XWayland) | ✅ | ✅ | ✅ | ✅ | ✅ (GNOME Shell 46) |
| **Windows 10/11** (x64) | ✅ | ✅ | ✅ | ✅ | — |
| **macOS 11+** (Apple Silicon & Intel) | ✅ | ✅ | ✅ | ✅ | — |

Semua platform memakai kode dan tampilan yang sama (Rust + GTK4). Perbedaan hanya pada lapisan jendela desktop (`src/platform.rs`) dan lokasi file konfigurasi/cache (`src/paths.rs`). Ekstensi top bar GNOME memang hanya ada di Linux karena merupakan komponen GNOME Shell.

---

## 🚀 Instalasi Satu Perintah

### 🐧 Linux (Zorin OS / Ubuntu / Debian / Fedora / Arch / openSUSE)

```bash
curl -fsSL https://raw.githubusercontent.com/fadilpradana/muslim-widget/main/install.sh | bash
```

Installer akan:
1. Memasang dependensi sistem bila belum ada (`libgtk-4-dev`, `libx11-dev`, `libdbus-1-dev`, `pkg-config`, compiler, `libnotify`, `curl`, `tar`) lewat `apt`/`dnf`/`pacman`/`zypper`.
2. Mengunduh binary rilis prebuilt `muslim-widget-linux-x86_64.tar.gz` (tanpa perlu Rust). Jika rilis tidak tersedia atau binary tidak cocok dengan sistem, installer otomatis memasang Rust (rustup) lalu mem-build dari source.
3. Memasang `~/.local/bin/muslim-widget`, ikon, launcher menu aplikasi, autostart cepat (`X-GNOME-Autostart-Delay=0`), dan ekstensi top bar GNOME `muslim-widget@local` bila GNOME terdeteksi.
4. Menjalankan widget sekarang (jika sesi grafis tersedia).

Opsi installer:

```bash
./install.sh --from-source    # paksa build dari source (butuh Rust/Cargo)
./install.sh --no-start       # pasang tanpa langsung menjalankan widget
./install.sh --no-extension   # lewati ekstensi top bar GNOME
./install.sh --uninstall      # lepas binary, launcher, autostart, ikon, ekstensi (config & cache tetap)
```

Atau jalankan langsung dari repo lokal:

```bash
git clone https://github.com/fadilpradana/muslim-widget.git
cd muslim-widget
./install.sh
```

> **Memuat ekstensi:** jika indikator belum muncul di top bar, logout lalu login kembali — atau pada sesi X11 tekan `Alt+F2`, ketik `r`, lalu `Enter`. Pastikan ekstensi `muslim-widget@local` aktif di *Extensions*.

### 🪟 Windows 10/11 (x64)

Buka **PowerShell** lalu jalankan:

```powershell
irm https://raw.githubusercontent.com/fadilpradana/muslim-widget/main/install.ps1 | iex
```

Installer akan mengunduh paket portable `muslim-widget-windows-x86_64.zip` (sudah berisi `muslim-widget.exe` + seluruh DLL GTK4, loader SVG, schema, ikon, fontconfig), memasangnya ke `%LOCALAPPDATA%\Programs\MuslimWidget`, serta membuat shortcut **Start Menu** (membuka Pengaturan) dan **Startup** (widget berjalan otomatis saat login). Tidak perlu memasang GTK atau Rust.

Opsi (dari repo lokal / PowerShell):

```powershell
.\install.ps1                 # pasang dari rilis terbaru
.\install.ps1 -NoLaunch       # pasang tanpa langsung menjalankan widget
.\install.ps1 -Uninstall      # lepas aplikasi, shortcut, dan autostart (config & cache tetap)
.\install.ps1 -Version v0.1.0 # pasang versi rilis tertentu
```

> Jika Windows SmartScreen menampilkan peringatan karena paket belum ditandatangani secara komersial, pilih **More info → Run anyway**. Paket juga bisa diunduh manual dari halaman [Releases](https://github.com/fadilpradana/muslim-widget/releases), diekstrak, lalu jalankan `muslim-widget.cmd`.

### 🍎 macOS 11+ (Apple Silicon & Intel)

Jalankan di **Terminal**:

```bash
curl -fsSL https://raw.githubusercontent.com/fadilpradana/muslim-widget/main/install-macos.sh | bash
```

Installer akan:
1. Mengunduh `Muslim Widget.app` siap pakai (`muslim-widget-macos-arm64.tar.gz` untuk Apple Silicon atau `muslim-widget-macos-x86_64.tar.gz` untuk Intel) yang sudah membundel GTK4, loader SVG, schema, ikon, dan fontconfig.
2. Jika rilis prebuilt belum tersedia atau arsitektur tidak cocok, installer memasang dependensi lewat Homebrew (`gtk4`, `librsvg`, `adwaita-icon-theme`, `dylibbundler`, `pkg-config`) untuk Apple Silicon, atau lewat conda-forge/micromamba (`gtk4`, `librsvg`, `adwaita-icon-theme`, `pkg-config`, `zlib`, `expat`, `libxml2-devel`, `gettext`) + `dylibbundler` Homebrew untuk Intel, memasang Rust via rustup bila perlu, lalu membangun `.app` dari source.
3. Memasang aplikasi ke `~/Applications/Muslim Widget.app` dan LaunchAgent autostart `~/Library/LaunchAgents/com.muslimwidget.desktop.plist`.

Opsi:

```bash
./install-macos.sh              # dari repo lokal (build dari source)
./install-macos.sh --from-source
./install-macos.sh --no-start   # pasang tanpa langsung menjalankan
./install-macos.sh --uninstall  # lepas aplikasi & LaunchAgent (config tetap)
```

> Saat pertama dibuka, macOS Gatekeeper dapat meminta konfirmasi karena aplikasi belum di-*notarize* (tanpa Apple Developer ID). Buka lewat **System Settings → Privacy & Security → Open Anyway**, atau klik kanan aplikasi → **Open**. Jika widget tidak muncul di desktop, pastikan **System Settings → Desktop & Dock → Stage Manager** tidak menutupinya dan izin **Notifications** untuk Muslim Widget diaktifkan.

---

## 🧰 Prasyarat Build dari Source

- **Linux**: GTK4 >= 4.14 (`libgtk-4-dev`), `libx11-dev`, `libdbus-1-dev`, `pkg-config`, compiler C, `librsvg2-bin` (opsional, untuk ikon `.ico`/`.icns`), `libnotify-bin`.
- **Windows**: MSYS2 **UCRT64** dengan `mingw-w64-ucrt-x86_64-gtk4`, `mingw-w64-ucrt-x86_64-librsvg`, `mingw-w64-ucrt-x86_64-rust`, `mingw-w64-ucrt-x86_64-pkgconf`, `mingw-w64-ucrt-x86_64-gcc`, `zip`, `python`.
- **macOS**: Homebrew `gtk4`, `librsvg`, `adwaita-icon-theme`, `dylibbundler`, `pkg-config` (Apple Silicon), atau conda-forge/micromamba untuk paket GTK4 + `dylibbundler` Homebrew (Intel), Rust stable.
- **Rust stable** & Cargo (semua platform).
- Internet **opsional** — hanya untuk deteksi lokasi IP (ip-api.com) dan sinkronisasi hari libur/Google Calendar.

### Build manual

```bash
git clone https://github.com/fadilpradana/muslim-widget.git
cd muslim-widget

# Linux / macOS
cargo build --release
cargo test --release      # 50 test lulus (+ 1 uji jaringan opsional)

# Windows (MSYS2 UCRT64)
cargo build --release
cargo test --release

# Cek versi tanpa membuka GUI
./target/release/muslim-widget --version
```

### Paket rilis manual

```bash
# Linux: tar.gz berisi binary + ekstensi + ikon
# Windows (MSYS2 UCRT64): zip portable lengkap dengan DLL GTK4
bash packaging/windows/package.sh dist

# macOS: bundel "Muslim Widget.app" + tar.gz
packaging/macos/make-app.sh target/release/muslim-widget "dist/Muslim Widget.app" 0.1.0
tar -C dist -czf dist/muslim-widget-macos-$(uname -m | sed 's/arm64/arm64/;s/x86_64/x86_64/').tar.gz "Muslim Widget.app"
```

Workflow GitHub Actions (`.github/workflows/build.yml`) otomatis menguji, membangun, dan mengemas Linux, Windows, macOS arm64, dan macOS x86_64 pada setiap push/PR. Saat tag `v*` dibuat (mis. `git tag v0.1.0 && git push origin v0.1.0`), keempat aset rilis langsung dipublikasikan ke halaman **Releases** dengan nama:

- `muslim-widget-linux-x86_64.tar.gz`
- `muslim-widget-windows-x86_64.zip`
- `muslim-widget-macos-arm64.tar.gz`
- `muslim-widget-macos-x86_64.tar.gz`

### Instalasi manual di Linux

```bash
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
Exec=env GDK_BACKEND=x11 $HOME/.local/bin/muslim-widget --settings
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
Exec=env GDK_BACKEND=x11 $HOME/.local/bin/muslim-widget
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
muslim-widget --version           # tampilkan versi (tanpa GUI)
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
Linux   : ~/.config/muslim-widget/config.json
Windows : %APPDATA%\muslim-widget\config.json
macOS   : ~/Library/Application Support/muslim-widget/config.json
```

Menutup jendela Pengaturan (`×`) **tidak** mematikan widget maupun indikator top bar.

---

## 📅 Hari Libur & Google Calendar (Gmail)

### Hari libur nasional
Aktif secara default. Sumber:
- Kalender publik Google **“Hari libur di Indonesia”** (`id.indonesian#holiday@group.v.calendar.google.com`).
- Cadangan offline bawaan 2025–2027 di `assets/holidays_id.json`.

Hari libur ditandai **titik kuning** di kalender; agenda mulai hari ini sampai akhir bulan tampil di bawah kalender (maks. 5 item terdekat). Data di-cache ke folder cache aplikasi (`~/.cache/muslim_widget_events.json` di Linux) dan disinkronkan ulang tiap 6 jam.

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

> **Privasi:** URL rahasia iCal hanya disimpan di konfigurasi lokal Anda dan tidak pernah dikirim ke server selain Google Calendar.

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

- Notifikasi dikirim dengan appname **“Muslim Widget”** melalui `notify-rust` (Linux: libnotify/DBus dengan fallback `notify-send`; Windows: Windows Toast; macOS: Notification Center dengan bundle ID `com.muslimwidget.desktop`).
- Deduplikasi persisten di file cache `muslim_widget_notif.json` dengan kunci `tanggal|nama_salat|jenis` (`before` / `at`).
- Jendela pengiriman sempit: pengingat sebelum hanya dikirim dalam 60 detik setelah momen `T − menit`; notifikasi tepat waktu hanya dalam `0..=60` detik setelah jadwal. Saat laptop bangun dari tidur, notifikasi yang terlewat tidak akan ditembakkan bertubi-tubi.
- Jika banner tidak muncul saat tes: pastikan **Jangan Ganggu (Do Not Disturb)** / **Focus Assist** tidak aktif, layar tidak terkunci, dan tidak ada aplikasi layar penuh yang menahan banner. Di macOS, izin notifikasi bisa diatur di **System Settings → Notifications → Muslim Widget**.

---

## 🗂️ Struktur Proyek

```text
muslim-widget/
├── src/
│   ├── main.rs       # entry point, widget desktop, tick, integrasi event/notifikasi
│   ├── platform.rs   # abstraksi jendela desktop: X11 / Win32 / AppKit
│   ├── paths.rs      # lokasi config & cache per OS (Linux/Windows/macOS)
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
│   └── x11.rs        # properti & pemindahan window X11 (x11rb, khusus Linux)
├── assets/
│   ├── icons/*.svg      # ikon colorful tiap waktu salat
│   └── holidays_id.json # cadangan hari libur 2025–2027
├── extension/           # ekstensi GNOME Shell 46 (muslim-widget@local)
│   ├── extension.js
│   ├── metadata.json
│   ├── stylesheet.css
│   └── icons/*.svg
├── docs/                # screenshot README
├── packaging/
│   ├── windows/         # script paket zip portable (MSYS2) + launcher .cmd/.vbs/.ps1
│   └── macos/           # make-app.sh pembuat "Muslim Widget.app" portabel
├── .github/workflows/   # CI/CD build & rilis Linux/Windows/macOS
├── install.sh           # installer Linux satu perintah
├── install.ps1          # installer Windows satu perintah
├── install-macos.sh     # installer macOS satu perintah
├── style.css
├── Cargo.toml
├── LICENSE
└── README.md
```

File runtime:

| Isi | Linux | Windows | macOS |
|---|---|---|---|
| Semua preferensi pengguna (`config.json`) | `~/.config/muslim-widget/` | `%APPDATA%\muslim-widget\` | `~/Library/Application Support/muslim-widget/` |
| Status untuk ekstensi top bar | `~/.cache/muslim_widget_status.json` | `%LOCALAPPDATA%\muslim_widget_status.json` | `~/Library/Caches/muslim_widget_status.json` |
| Cache hari libur & Google Calendar | `~/.cache/muslim_widget_events.json` | `%LOCALAPPDATA%\muslim_widget_events.json` | `~/Library/Caches/muslim_widget_events.json` |
| Deduplikasi notifikasi | `~/.cache/muslim_widget_notif.json` | `%LOCALAPPDATA%\muslim_widget_notif.json` | `~/Library/Caches/muslim_widget_notif.json` |
| Cache lokasi IP | `~/.cache/muslim_widget_loc.json` | `%LOCALAPPDATA%\muslim_widget_loc.json` | `~/Library/Caches/muslim_widget_loc.json` |

Environment `MUSLIM_WIDGET_CONFIG_DIR` dan `MUSLIM_WIDGET_CACHE_DIR` dapat dipakai untuk menimpa folder konfigurasi/cache di platform mana pun.

---

## ❓ Troubleshooting

- **Widget tidak muncul / tidak ada di desktop** — Linux: cek `pgrep -ax muslim-widget` dan pastikan sesi X11 (`echo $XDG_SESSION_TYPE`), lalu jalankan `muslim-widget` dari terminal. Windows: jalankan `%LOCALAPPDATA%\Programs\MuslimWidget\muslim-widget.cmd` dari PowerShell untuk melihat pesan error. macOS: jalankan `"~/Applications/Muslim Widget.app/Contents/MacOS/muslim-widget"` dari Terminal. Jika opsi *Tampilkan widget di desktop* mati, aktifkan di **Pengaturan → Posisi Widget**.
- **Widget tertutup jendela lain** — di Linux pastikan Window Manager mendukung EWMH (`_NET_WM_STATE_BELOW`); di Windows/macOS widget sengaja diletakkan di lapisan paling bawah (di atas wallpaper, di bawah jendela aplikasi) dan tidak muncul di taskbar/Dock/Alt+Tab.
- **Top bar GNOME tidak tersedia di Windows/macOS** — indikator top bar adalah ekstensi GNOME Shell sehingga memang hanya ada di Linux. Fitur lain berjalan normal.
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
