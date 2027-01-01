# Muslim Widget — installer Windows satu perintah.
#
# Pemakaian (PowerShell):
#   irm https://raw.githubusercontent.com/fadilpradana/muslim-widget/main/install.ps1 | iex
#   .\install.ps1                 # dari repo lokal
#   .\install.ps1 -Uninstall      # lepas pemasangan
#   .\install.ps1 -NoLaunch       # pasang tanpa langsung menjalankan
#   .\install.ps1 -Version v0.2.0 # pasang versi rilis tertentu
#
# Memasang aplikasi ke:
#   %LOCALAPPDATA%\Programs\MuslimWidget
# Memakai installer resmi (muslim-widget-setup-x86_64.exe) bila tersedia,
# dengan cadangan zip portable (muslim-widget-windows-x86_64.zip).

param(
    [string]$Version = "latest",
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA "Programs\MuslimWidget"),
    [switch]$Uninstall,
    [switch]$NoLaunch
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

function Say($msg) { Write-Host "[Muslim Widget] $msg" -ForegroundColor Cyan }
function Ok($msg)  { Write-Host "  OK  $msg" -ForegroundColor Green }
function Warn($msg) { Write-Host "  !   $msg" -ForegroundColor Yellow }

$RepoUrl = "https://github.com/fadilpradana/muslim-widget"
$StartMenu = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
$StartupDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\Startup"
$StartShortcut = Join-Path $StartMenu "Muslim Widget.lnk"
$AutoShortcut = Join-Path $StartupDir "Muslim Widget.lnk"
$WScript = Join-Path $env:WINDIR "System32\wscript.exe"

function Stop-Widget {
    Get-Process -Name "muslim-widget" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 400
}

if ($Uninstall) {
    Say "Melepas Muslim Widget..."
    Stop-Widget
    $uninstaller = Join-Path $InstallDir "unins000.exe"
    if (Test-Path $uninstaller) {
        Start-Process -FilePath $uninstaller -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART" -Wait
    }
    Remove-Item -Force -ErrorAction SilentlyContinue $StartShortcut, $AutoShortcut
    if (Test-Path $InstallDir) { Remove-Item -Recurse -Force $InstallDir }
    Ok "Aplikasi, shortcut, dan autostart dihapus."
    Ok "Konfigurasi (%APPDATA%\muslim-widget) dan cache tetap disimpan."
    exit 0
}

if ($Version -eq "latest") {
    $ReleaseBase = "$RepoUrl/releases/latest/download"
} else {
    $ReleaseBase = "$RepoUrl/releases/download/$Version"
}
$SetupUrl = "$ReleaseBase/muslim-widget-setup-x86_64.exe"
$ZipUrl = "$ReleaseBase/muslim-widget-windows-x86_64.zip"

$TmpRoot = Join-Path ([IO.Path]::GetTempPath()) ("muslim-widget-" + [Guid]::NewGuid().ToString("N"))
$SetupPath = Join-Path $TmpRoot "muslim-widget-setup.exe"
$ZipPath = Join-Path $TmpRoot "muslim-widget.zip"
$ExtractDir = Join-Path $TmpRoot "extract"
New-Item -ItemType Directory -Force -Path $TmpRoot, $ExtractDir | Out-Null

function Print-Footer {
    Write-Host ""
    Write-Host "Muslim Widget siap dipakai!" -ForegroundColor Green
    Write-Host "  - Pengaturan : Start Menu -> Muslim Widget, atau: `"$InstallDir\muslim-widget.cmd`" --settings"
    Write-Host "  - Geser widget: Alt + drag, atau klik kanan -> Mode Geser"
    Write-Host "  - Config     : $env:APPDATA\muslim-widget\config.json"
    Write-Host "  - Lepas      : .\install.ps1 -Uninstall"
}

try {
    # ── 1) Coba installer resmi (.exe, Inno Setup) ─────────────────────────
    $useSetup = $false
    try {
        Say "Mengunduh installer Muslim Widget..."
        Invoke-WebRequest -Uri $SetupUrl -OutFile $SetupPath -UseBasicParsing
        if ((Get-Item $SetupPath).Length -gt 100KB) { $useSetup = $true }
    } catch {
        $useSetup = $false
    }

    if ($useSetup) {
        Say "Menjalankan installer ke $InstallDir ..."
        Stop-Widget
        $setupArgs = @(
            "/VERYSILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            "/SP-",
            "/DIR=`"$InstallDir`""
        )
        $proc = Start-Process -FilePath $SetupPath -ArgumentList $setupArgs -PassThru -Wait
        if ($proc.ExitCode -ne 0) {
            throw "Installer gagal (exit code $($proc.ExitCode))."
        }
        # Pastikan runtime (loaders.cache & fonts.conf) termaterialisasi.
        $setupScript = Join-Path $InstallDir "setup-runtime.ps1"
        if (Test-Path $setupScript) { & $setupScript -Root $InstallDir }
        Ok "Aplikasi terpasang melalui installer."
        if (-not $NoLaunch) {
            $launcher = Join-Path $InstallDir "launch.vbs"
            if (Test-Path $launcher) {
                Start-Process -FilePath $WScript -ArgumentList "`"$launcher`""
                Ok "Muslim Widget dijalankan."
            }
        }
        Print-Footer
        exit 0
    }

    # ── 2) Cadangan: zip portable ──────────────────────────────────────────
    Warn "Installer .exe tidak dapat diunduh — memakai paket zip portable."
    Say "Mengunduh Muslim Widget untuk Windows..."
    try {
        Invoke-WebRequest -Uri $ZipUrl -OutFile $ZipPath -UseBasicParsing
    } catch {
        throw "Gagal mengunduh paket rilis ($ZipUrl). Pastikan rilis sudah tersedia dan koneksi internet aktif. Detail: $($_.Exception.Message)"
    }
    Expand-Archive -Path $ZipPath -DestinationPath $ExtractDir -Force
    if (-not (Test-Path (Join-Path $ExtractDir "bin\muslim-widget.exe"))) {
        throw "Isi paket rilis tidak valid (bin\muslim-widget.exe tidak ditemukan)."
    }

    Say "Memasang ke $InstallDir ..."
    Stop-Widget
    if (Test-Path $InstallDir) { Remove-Item -Recurse -Force $InstallDir }
    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    Copy-Item -Path (Join-Path $ExtractDir "*") -Destination $InstallDir -Recurse -Force

    # 1) Materialisasi loaders.cache & fonts.conf dengan path absolut folder instalasi.
    $setupScript = Join-Path $InstallDir "setup-runtime.ps1"
    if (Test-Path $setupScript) {
        & $setupScript -Root $InstallDir
    }

    # 2) Shortcut Start Menu (membuka Pengaturan) & Startup (widget otomatis).
    $shell = New-Object -ComObject WScript.Shell
    New-Item -ItemType Directory -Force -Path $StartMenu, $StartupDir | Out-Null
    $icon = Join-Path $InstallDir "muslim-widget.ico"
    $launcher = Join-Path $InstallDir "launch.vbs"

    $lnk = $shell.CreateShortcut($StartShortcut)
    $lnk.TargetPath = $WScript
    $lnk.Arguments = "`"$launcher`" --settings"
    $lnk.WorkingDirectory = $InstallDir
    $lnk.Description = "Muslim Widget — Pengaturan"
    if (Test-Path $icon) { $lnk.IconLocation = "$icon,0" }
    $lnk.Save()

    $lnk2 = $shell.CreateShortcut($AutoShortcut)
    $lnk2.TargetPath = $WScript
    $lnk2.Arguments = "`"$launcher`""
    $lnk2.WorkingDirectory = $InstallDir
    $lnk2.Description = "Muslim Widget — widget jadwal salat"
    if (Test-Path $icon) { $lnk2.IconLocation = "$icon,0" }
    $lnk2.Save()

    Ok "Aplikasi, shortcut, dan autostart terpasang."

    if (-not $NoLaunch) {
        Start-Process -FilePath $WScript -ArgumentList "`"$launcher`""
        Ok "Muslim Widget dijalankan."
    }

    Print-Footer
} finally {
    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $TmpRoot
}
