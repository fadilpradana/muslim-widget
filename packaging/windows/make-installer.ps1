# Bangun installer Windows (.exe) dari hasil packaging/windows/package.sh.
# Pemakaian (PowerShell):
#   .\packaging\windows\make-installer.ps1
#   .\packaging\windows\make-installer.ps1 -Version 0.2.0
param(
    [string]$Version = "",
    [string]$StageDir = "",
    [string]$OutDir = ""
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
if (-not $Version) {
    $cargo = Get-Content (Join-Path $Root "Cargo.toml") -Raw
    if ($cargo -match '(?m)^version\s*=\s*"([^"]+)"') { $Version = $Matches[1] } else { $Version = "0.0.0" }
}
if (-not $StageDir) { $StageDir = Join-Path $Root "dist\muslim-widget-windows" }
if (-not $OutDir) { $OutDir = Join-Path $Root "dist" }
$StageDir = [IO.Path]::GetFullPath($StageDir)
$OutDir = [IO.Path]::GetFullPath($OutDir)
if (-not (Test-Path (Join-Path $StageDir "bin\muslim-widget.exe"))) {
    throw "Stage belum siap: $StageDir (jalankan packaging/windows/package.sh terlebih dahulu)"
}

$Iscc = $null
$cmd = Get-Command ISCC.exe -ErrorAction SilentlyContinue
if ($cmd) { $Iscc = $cmd.Source }
if (-not $Iscc) {
    foreach ($p in @(
        "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
        "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
        "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
    )) {
        if ($p -and (Test-Path $p)) { $Iscc = $p; break }
    }
}
if (-not $Iscc) {
    $choco = Get-Command choco.exe -ErrorAction SilentlyContinue
    if (-not $choco) { throw "Inno Setup (ISCC.exe) tidak ditemukan dan Chocolatey tidak tersedia. Pasang Inno Setup 6 terlebih dahulu." }
    Write-Host "[Muslim Widget] Memasang Inno Setup via Chocolatey..." -ForegroundColor Cyan
    & choco install innosetup --no-progress -y | Out-Host
    foreach ($p in @(
        "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
        "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
    )) {
        if ($p -and (Test-Path $p)) { $Iscc = $p; break }
    }
    if (-not $Iscc) {
        $pkg = Get-ChildItem "${env:ProgramFiles(x86)}\Inno Setup*" -Filter ISCC.exe -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($pkg) { $Iscc = $pkg.FullName }
    }
}
if (-not $Iscc) { throw "ISCC.exe tidak ditemukan setelah pemasangan Inno Setup." }

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$iss = Join-Path $PSScriptRoot "muslim-widget.iss"
Write-Host "[Muslim Widget] Membangun installer dengan $Iscc ..." -ForegroundColor Cyan
& $Iscc "/DAppVersion=$Version" "/DStageDir=$StageDir" "/DOutputDir=$OutDir" $iss
if ($LASTEXITCODE -ne 0) { throw "ISCC gagal (exit code $LASTEXITCODE)" }
$out = Join-Path $OutDir "muslim-widget-setup-x86_64.exe"
if (-not (Test-Path $out)) { throw "Installer tidak ditemukan: $out" }
$size = [math]::Round((Get-Item $out).Length / 1MB, 1)
Write-Host "Installer Windows dibuat: $out ($size MB)" -ForegroundColor Green
