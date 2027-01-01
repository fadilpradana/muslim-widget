//! Pemeriksaan update GitHub Releases dan update otomatis lintas platform.
//!
//! - `check_latest()` membaca rilis terbaru (`releases/latest`) dari GitHub.
//! - `download_and_stage()` mengunduh aset yang sesuai cara pemasangan:
//!   * Linux AppImage  : mengganti berkas AppImage di tempat (atomik) lalu restart.
//!   * Linux ~/.local/bin: mengekstrak tar.gz rilis, mengganti binary + ekstensi + ikon.
//!   * Windows         : mengunduh installer `.exe` (Inno Setup) lalu menjalankan helper.
//!   * macOS `.app`    : mengunduh tar.gz, helper mengganti bundle `.app` lalu `open`.
//! - Pemasangan sistem (mis. `.deb`/`.rpm` di `/usr`) tidak ditimpa langsung;
//!   pengguna diberi tahu untuk memperbarui lewat manajer paket / halaman rilis.

use crate::{notify, paths};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RELEASES_URL: &str = "https://github.com/fadilpradana/muslim-widget/releases/latest";
const API_LATEST: &str =
    "https://api.github.com/repos/fadilpradana/muslim-widget/releases/latest";
/// Interval cek update otomatis (6 jam), sama seperti sinkronisasi kalender.
pub const CHECK_INTERVAL_SECS: i64 = 6 * 3600;

/// Pesan dari thread pengecekan/pemasangan update ke main thread.
#[derive(Debug)]
pub enum UpdateMsg {
    Checked {
        manual: bool,
        result: Result<ReleaseInfo, String>,
    },
    Installed {
        result: Result<StagedUpdate, String>,
    },
}

/// Informasi rilis terbaru dari GitHub.
#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub version: String,
    pub tag: String,
    pub html_url: String,
    pub assets: HashMap<String, String>,
}

/// Status update yang dipersistensi di cache (`muslim_widget_update.json`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct UpdateState {
    /// Versi yang notifikasi ketersediaannya sudah pernah dikirim.
    pub notified_version: String,
    /// Versi yang sudah dicoba dipasang otomatis (mencegah loop/retry berulang).
    pub auto_attempted_version: String,
    /// Unix timestamp pengecekan terakhir yang berhasil.
    pub last_check: i64,
}

pub fn state_path() -> PathBuf {
    paths::cache_file("muslim_widget_update.json")
}

pub fn load_state() -> UpdateState {
    fs::read_to_string(state_path())
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save_state(state: &UpdateState) {
    let path = state_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(state) {
        let tmp = path.with_extension("json.tmp");
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, &path);
        }
    }
}

fn now_epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Versi terbaru dari GitHub Releases.
pub fn fetch_latest() -> Result<ReleaseInfo, String> {
    let resp = ureq::get(API_LATEST)
        .set("User-Agent", &format!("muslim-widget/{CURRENT_VERSION}"))
        .set("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(20))
        .call()
        .map_err(|e| format!("tidak dapat menghubungi GitHub ({e})"))?;
    let value: serde_json::Value = resp
        .into_json()
        .map_err(|e| format!("respons GitHub tidak valid ({e})"))?;
    parse_release(&value)
}

pub fn parse_release(value: &serde_json::Value) -> Result<ReleaseInfo, String> {
    let tag = value
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    if version.is_empty() {
        return Err("rilis terbaru tidak memiliki tag versi".to_string());
    }
    let html_url = value
        .get("html_url")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(RELEASES_URL)
        .to_string();
    let mut assets = HashMap::new();
    if let Some(list) = value.get("assets").and_then(|v| v.as_array()) {
        for item in list {
            let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let url = item
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if !name.is_empty() && !url.is_empty() {
                assets.insert(name.to_string(), url.to_string());
            }
        }
    }
    Ok(ReleaseInfo {
        version,
        tag,
        html_url,
        assets,
    })
}

/// Pecah string versi (`v0.2.0`, `0.2.0-rc1`) menjadi komponen numerik.
pub fn version_parts(input: &str) -> Vec<u64> {
    let s = input
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['-', '+'])
        .next()
        .unwrap_or("");
    s.split('.')
        .map(|p| p.parse::<u64>().unwrap_or(0))
        .collect()
}

/// `true` bila `latest` lebih baru daripada `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    let a = version_parts(latest);
    let b = version_parts(current);
    let n = a.len().max(b.len());
    for i in 0..n {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

/// Cara Muslim Widget terpasang di mesin ini, menentukan aset update.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallKind {
    LinuxBinary(PathBuf),
    LinuxAppImage(PathBuf),
    WindowsSetup(PathBuf),
    MacApp(PathBuf),
    Unsupported(String),
}

/// Strategi memulai ulang aplikasi setelah update terpasang.
#[derive(Debug, Clone)]
pub enum RestartKind {
    /// Linux: jalankan ulang binary/AppImage di path tersebut setelah proses lama keluar.
    Exec(PathBuf),
    /// Windows: jalankan installer Inno Setup diam-diam ke folder instalasi lalu buka widget.
    WindowsSetup { setup: PathBuf, dir: PathBuf },
    /// macOS: ganti bundle `.app` dengan isi arsip lalu buka ulang via `open`.
    MacApp { archive: PathBuf, app: PathBuf },
}

/// Hasil tahap unduh/siapkan update yang siap dipasang & di-restart.
#[derive(Debug, Clone)]
pub struct StagedUpdate {
    pub version: String,
    pub restart: RestartKind,
}

fn dir_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".mw-update-probe-{}", std::process::id()));
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

#[cfg(target_os = "macos")]
fn mac_app_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    // .../Muslim Widget.app/Contents/MacOS/muslim-widget-bin
    let app = exe.parent()?.parent()?.parent()?;
    if app.extension().and_then(|s| s.to_str()) == Some("app") {
        Some(app.to_path_buf())
    } else {
        None
    }
}

/// Deteksi cara pemasangan saat ini.
pub fn detect_install_kind() -> InstallKind {
    #[cfg(target_os = "linux")]
    {
        if let Ok(appimage) = std::env::var("APPIMAGE") {
            let path = PathBuf::from(&appimage);
            if path.is_file() {
                return InstallKind::LinuxAppImage(path);
            }
        }
        let exe = match std::env::current_exe() {
            Ok(p) => p.canonicalize().unwrap_or(p),
            Err(_) => return InstallKind::Unsupported("lokasi binary tidak diketahui".to_string()),
        };
        let Some(parent) = exe.parent() else {
            return InstallKind::Unsupported("folder binary tidak diketahui".to_string());
        };
        if dir_writable(parent) {
            return InstallKind::LinuxBinary(exe);
        }
        return InstallKind::Unsupported(
            "instalasi sistem (mis. paket .deb/.rpm di /usr) — perbarui lewat manajer paket atau unduh rilis baru"
                .to_string(),
        );
    }
    #[cfg(target_os = "windows")]
    {
        match std::env::current_exe() {
            Ok(exe) => {
                let Some(dir) = exe.parent() else {
                    return InstallKind::Unsupported("folder aplikasi tidak diketahui".to_string());
                };
                if dir_writable(dir) {
                    InstallKind::WindowsSetup(dir.to_path_buf())
                } else {
                    InstallKind::Unsupported(
                        "folder instalasi tidak dapat ditulis — jalankan installer baru sebagai pengguna yang sama atau unduh manual"
                            .to_string(),
                    )
                }
            }
            Err(_) => InstallKind::Unsupported("lokasi aplikasi tidak diketahui".to_string()),
        }
    }
    #[cfg(target_os = "macos")]
    {
        match mac_app_bundle() {
            Some(app) => {
                let parent_ok = app.parent().map(dir_writable).unwrap_or(false);
                if parent_ok {
                    InstallKind::MacApp(app)
                } else {
                    InstallKind::Unsupported(
                        "folder aplikasi tidak dapat ditulis — jalankan installer .pkg/.dmg atau unduh manual"
                            .to_string(),
                    )
                }
            }
            None => InstallKind::Unsupported(
                "aplikasi tidak dijalankan dari bundle .app — unduh rilis manual".to_string(),
            ),
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        InstallKind::Unsupported("platform ini belum mendukung update otomatis".to_string())
    }
}

/// Apakah update otomatis dapat dipasang di mesin ini (dan asetnya tersedia).
pub fn auto_update_supported(info: Option<&ReleaseInfo>) -> bool {
    let kind = detect_install_kind();
    if matches!(kind, InstallKind::Unsupported(_)) {
        return false;
    }
    match info {
        Some(info) => {
            let asset = match &kind {
                InstallKind::LinuxAppImage(_) => "muslim-widget-linux-x86_64.AppImage",
                other => platform_asset_name_for(other),
            };
            !asset.is_empty() && info.assets.contains_key(asset)
        }
        None => true,
    }
}

fn platform_asset_name_for(kind: &InstallKind) -> &'static str {
    match kind {
        InstallKind::LinuxBinary(_) => "muslim-widget-linux-x86_64.tar.gz",
        InstallKind::LinuxAppImage(_) => "muslim-widget-linux-x86_64.AppImage",
        InstallKind::WindowsSetup(_) => "muslim-widget-setup-x86_64.exe",
        InstallKind::MacApp(_) => {
            if cfg!(target_arch = "aarch64") {
                "muslim-widget-macos-arm64.tar.gz"
            } else {
                "muslim-widget-macos-x86_64.tar.gz"
            }
        }
        InstallKind::Unsupported(_) => "",
    }
}

fn download_to(url: &str, dest: &Path) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("tidak dapat membuat folder unduhan ({e})"))?;
    }
    let resp = ureq::get(url)
        .set("User-Agent", &format!("muslim-widget/{CURRENT_VERSION}"))
        .timeout(Duration::from_secs(180))
        .call()
        .map_err(|e| format!("gagal mengunduh update ({e})"))?;
    let mut reader = resp.into_reader();
    let mut file = fs::File::create(dest)
        .map_err(|e| format!("tidak dapat menulis berkas update ({e})"))?;
    io::copy(&mut reader, &mut file).map_err(|e| format!("unduhan terputus ({e})"))?;
    let _ = file.sync_all();
    Ok(())
}

fn unique_temp(prefix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("{prefix}-{}-{nanos}", std::process::id()))
}

fn extract_tar_gz(archive: &Path, dest: &Path) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|e| format!("tidak dapat membuat folder ekstrak ({e})"))?;
    let status = Command::new("tar")
        .arg("-xzf")
        .arg(archive)
        .arg("-C")
        .arg(dest)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("perintah tar tidak tersedia ({e})"))?;
    if !status.success() {
        return Err("gagal mengekstrak arsip update".to_string());
    }
    Ok(())
}

#[cfg(unix)]
fn set_executable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("tidak dapat mengatur izin executable ({e})"))
}

#[cfg(not(unix))]
fn set_executable(_path: &Path) -> Result<(), String> {
    Ok(())
}

fn copy_dir_contents(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_contents(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), &to)?;
        }
    }
    Ok(())
}

/// Unduh & siapkan update sesuai cara pemasangan. Untuk Linux binary/AppImage,
/// penggantian berkas dilakukan di sini; Windows/macOS menyiapkan berkas lalu
/// restart helper yang mengganti setelah proses lama berhenti.
pub fn download_and_stage(info: &ReleaseInfo) -> Result<StagedUpdate, String> {
    let kind = detect_install_kind();
    let asset_name = match &kind {
        InstallKind::LinuxAppImage(_) => "muslim-widget-linux-x86_64.AppImage",
        other => platform_asset_name_for(other),
    };
    if asset_name.is_empty() {
        return Err(match kind {
            InstallKind::Unsupported(reason) => reason,
            _ => "aset update untuk platform ini tidak tersedia".to_string(),
        });
    }
    let url = info
        .assets
        .get(asset_name)
        .cloned()
        .ok_or_else(|| format!("aset {asset_name} tidak ditemukan pada rilis v{}", info.version))?;

    match kind {
        InstallKind::LinuxAppImage(path) => {
            let parent = path
                .parent()
                .ok_or_else(|| "folder AppImage tidak diketahui".to_string())?;
            let tmp = parent.join(format!(
                ".{}.update-{}",
                path.file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("muslim-widget.AppImage"),
                std::process::id()
            ));
            let result = (|| -> Result<(), String> {
                download_to(&url, &tmp)?;
                set_executable(&tmp)?;
                fs::rename(&tmp, &path)
                    .map_err(|e| format!("tidak dapat mengganti AppImage ({e})"))?;
                Ok(())
            })();
            if result.is_err() {
                let _ = fs::remove_file(&tmp);
            }
            result?;
            Ok(StagedUpdate {
                version: info.version.clone(),
                restart: RestartKind::Exec(path),
            })
        }
        InstallKind::LinuxBinary(exe) => {
            let tmpdir = unique_temp("mw-linux-update");
            let archive = tmpdir.join("release.tar.gz");
            let result = (|| -> Result<(), String> {
                fs::create_dir_all(&tmpdir).map_err(|e| format!("tidak dapat membuat folder sementara ({e})"))?;
                download_to(&url, &archive)?;
                let extract = tmpdir.join("extract");
                extract_tar_gz(&archive, &extract)?;
                let new_bin = extract.join("muslim-widget");
                if !new_bin.is_file() {
                    return Err("arsip update tidak berisi binary muslim-widget".to_string());
                }
                let parent = exe
                    .parent()
                    .ok_or_else(|| "folder binary tidak diketahui".to_string())?;
                let staged = parent.join(format!(".muslim-widget-update-{}", std::process::id()));
                fs::copy(&new_bin, &staged)
                    .map_err(|e| format!("tidak dapat menyalin binary baru ({e})"))?;
                set_executable(&staged)?;
                fs::rename(&staged, &exe).map_err(|e| {
                    let _ = fs::remove_file(&staged);
                    format!("tidak dapat mengganti binary ({e})")
                })?;

                // Perbarui ekstensi GNOME & ikon bila terpasang (best-effort).
                if let Some(home) = std::env::var_os("HOME") {
                    let home = PathBuf::from(home);
                    let ext_dst = home
                        .join(".local/share/gnome-shell/extensions/muslim-widget@local");
                    let ext_src = extract.join("extension");
                    if ext_dst.is_dir() && ext_src.is_dir() {
                        let _ = copy_dir_contents(&ext_src, &ext_dst);
                    }
                    let icon_dst = home
                        .join(".local/share/icons/hicolor/scalable/apps/muslim-widget.svg");
                    let icon_src = extract.join("assets/icons/subuh.svg");
                    if icon_dst.is_file() && icon_src.is_file() {
                        let _ = fs::copy(&icon_src, &icon_dst);
                    }
                }
                Ok(())
            })();
            let _ = fs::remove_dir_all(&tmpdir);
            result?;
            Ok(StagedUpdate {
                version: info.version.clone(),
                restart: RestartKind::Exec(exe),
            })
        }
        InstallKind::WindowsSetup(dir) => {
            let dest = std::env::temp_dir().join(format!(
                "muslim-widget-setup-{}.exe",
                info.version
            ));
            download_to(&url, &dest)?;
            Ok(StagedUpdate {
                version: info.version.clone(),
                restart: RestartKind::WindowsSetup { setup: dest, dir },
            })
        }
        InstallKind::MacApp(app) => {
            let tmpdir = unique_temp("mw-macos-update");
            let archive = tmpdir.join("MuslimWidget.tar.gz");
            let result = (|| -> Result<(), String> {
                fs::create_dir_all(&tmpdir)
                    .map_err(|e| format!("tidak dapat membuat folder sementara ({e})"))?;
                download_to(&url, &archive)?;
                Ok(())
            })();
            if let Err(e) = result {
                let _ = fs::remove_dir_all(&tmpdir);
                return Err(e);
            }
            Ok(StagedUpdate {
                version: info.version.clone(),
                restart: RestartKind::MacApp { archive, app },
            })
        }
        InstallKind::Unsupported(reason) => Err(reason),
    }
}

/// Jalankan helper yang menunggu proses lama selesai lalu memulai aplikasi baru.
pub fn spawn_restart(restart: &RestartKind) -> Result<(), String> {
    match restart {
        RestartKind::Exec(path) => {
            Command::new("sh")
                .arg("-c")
                .arg("sleep 1; exec \"$0\"")
                .arg(path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map(|_| ())
                .map_err(|e| format!("gagal menjalankan ulang aplikasi ({e})"))
        }
        RestartKind::WindowsSetup { setup, dir } => {
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                let helper = std::env::temp_dir().join(format!(
                    "mw-update-{}.ps1",
                    std::process::id()
                ));
                let script = r#"param([int]$WaitPid, [string]$Setup, [string]$Dir)
try { Wait-Process -Id $WaitPid -Timeout 30 -ErrorAction SilentlyContinue } catch {}
Start-Sleep -Milliseconds 800
$argLine = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /DIR="' + $Dir + '"'
try { Start-Process -FilePath $Setup -ArgumentList $argLine -Wait } catch {}
$launcher = Join-Path $Dir 'launch.vbs'
if (Test-Path $launcher) {
  try { Start-Process -FilePath (Join-Path $env:WINDIR 'System32\wscript.exe') -ArgumentList ('"' + $launcher + '"') } catch {}
}
Remove-Item -Force $Setup -ErrorAction SilentlyContinue
Remove-Item -Force $PSCommandPath -ErrorAction SilentlyContinue
"#;
                fs::write(&helper, script)
                    .map_err(|e| format!("gagal menulis helper update ({e})"))?;
                Command::new("powershell.exe")
                    .args([
                        "-NoProfile",
                        "-ExecutionPolicy",
                        "Bypass",
                        "-WindowStyle",
                        "Hidden",
                        "-File",
                    ])
                    .arg(&helper)
                    .arg("-WaitPid")
                    .arg(std::process::id().to_string())
                    .arg("-Setup")
                    .arg(setup)
                    .arg("-Dir")
                    .arg(dir)
                    .creation_flags(0x08000000) // CREATE_NO_WINDOW
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .map(|_| ())
                    .map_err(|e| format!("gagal menjalankan helper update ({e})"))
            }
            #[cfg(not(target_os = "windows"))]
            {
                let _ = (setup, dir);
                Err("update Windows hanya didukung di Windows".to_string())
            }
        }
        RestartKind::MacApp { archive, app } => {
            #[cfg(target_os = "macos")]
            {
                let helper = std::env::temp_dir().join(format!(
                    "mw-update-{}.sh",
                    std::process::id()
                ));
                let script = r#"#!/bin/sh
sleep 2
DEST="$1"
ARCHIVE="$2"
TMP="$(mktemp -d "${TMPDIR:-/tmp}/mw-update.XXXXXX")"
if tar -xzf "$ARCHIVE" -C "$TMP" 2>/dev/null && [ -d "$TMP/Muslim Widget.app" ]; then
  BACKUP="${DEST}.old.$$"
  rm -rf "$BACKUP" 2>/dev/null || true
  if [ -d "$DEST" ]; then mv "$DEST" "$BACKUP" 2>/dev/null || true; fi
  if mv "$TMP/Muslim Widget.app" "$DEST" 2>/dev/null; then
    xattr -dr com.apple.quarantine "$DEST" >/dev/null 2>&1 || true
    rm -rf "$BACKUP" 2>/dev/null || true
    open -na "$DEST" >/dev/null 2>&1 || open "$DEST" >/dev/null 2>&1 || true
  else
    if [ -d "$BACKUP" ] && [ ! -d "$DEST" ]; then mv "$BACKUP" "$DEST" 2>/dev/null || true; fi
  fi
fi
rm -rf "$TMP" "$ARCHIVE" "$0" 2>/dev/null || true
"#;
                fs::write(&helper, script)
                    .map_err(|e| format!("gagal menulis helper update ({e})"))?;
                set_executable(&helper)?;
                Command::new("/bin/sh")
                    .arg(&helper)
                    .arg(app)
                    .arg(archive)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .map(|_| ())
                    .map_err(|e| format!("gagal menjalankan helper update ({e})"))
            }
            #[cfg(not(target_os = "macos"))]
            {
                let _ = (archive, app);
                Err("update macOS hanya didukung di macOS".to_string())
            }
        }
    }
}

pub fn send_update_available(info: &ReleaseInfo) {
    notify::send(
        &format!("Update Muslim Widget v{} tersedia", info.version),
        &format!(
            "Versi v{} tersedia (terpasang v{}). Buka Pengaturan → Umum → Cek Update, atau kunjungi halaman rilis untuk memasang pembaruan.",
            info.version, CURRENT_VERSION
        ),
    );
}

pub fn send_up_to_date() {
    notify::send(
        "Muslim Widget sudah terbaru",
        &format!("Versi v{CURRENT_VERSION} adalah versi terbaru saat ini."),
    );
}

pub fn send_update_installed(version: &str) {
    notify::send(
        "Muslim Widget diperbarui",
        &format!("Versi v{version} berhasil dipasang. Aplikasi akan dimulai ulang otomatis..."),
    );
}

pub fn send_update_failed(err: &str) {
    notify::send(
        "Update otomatis gagal",
        &format!(
            "{err}. Buka Pengaturan → Umum untuk detail atau unduh manual dari halaman rilis."
        ),
    );
}

/// Apakah sudah waktunya cek otomatis berdasarkan timestamp terakhir.
pub fn check_due(last_check: i64) -> bool {
    now_epoch() - last_check >= CHECK_INTERVAL_SECS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_version_detection() {
        assert!(is_newer("v0.3.0", "0.2.0"));
        assert!(is_newer("0.2.1", "0.2.0"));
        assert!(is_newer("1.0", "0.9.9"));
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(is_newer("0.2.0", "0.1.9"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("v0.2.0", "0.2.0"));
        assert!(!is_newer("0.1.9", "0.2.0"));
        assert!(!is_newer("0.2", "0.2.0"));
        assert!(!is_newer("", "0.2.0"));
    }

    #[test]
    fn parse_release_reads_assets() {
        let json: serde_json::Value = serde_json::json!({
            "tag_name": "v0.3.0",
            "html_url": "https://github.com/fadilpradana/muslim-widget/releases/tag/v0.3.0",
            "assets": [
                {"name": "muslim-widget-linux-x86_64.tar.gz", "browser_download_url": "https://example.test/linux.tar.gz"},
                {"name": "muslim-widget-setup-x86_64.exe", "browser_download_url": "https://example.test/setup.exe"}
            ]
        });
        let info = parse_release(&json).unwrap();
        assert_eq!(info.version, "0.3.0");
        assert_eq!(info.tag, "v0.3.0");
        assert_eq!(
            info.assets.get("muslim-widget-setup-x86_64.exe").map(String::as_str),
            Some("https://example.test/setup.exe")
        );
    }

    #[test]
    fn parse_release_rejects_empty_tag() {
        let json: serde_json::Value = serde_json::json!({"tag_name": "", "assets": []});
        assert!(parse_release(&json).is_err());
    }
}
