# Materialisasi konfigurasi runtime (loaders.cache + fonts.conf) dengan path
# absolut folder tempat Muslim Widget berada. Dipanggil oleh muslim-widget.cmd
# (sekali saat lokasi folder berubah) dan oleh install.ps1.
param([string]$Root = "")

$ErrorActionPreference = "SilentlyContinue"
if (-not $Root) {
    $Root = Split-Path -Parent $MyInvocation.MyCommand.Path
}
$Root = $Root.TrimEnd("\", "/")
$posix = ($Root -replace "\\", "/")
$winFonts = (Join-Path $env:WINDIR "Fonts") -replace "\\", "/"
$userFonts = (Join-Path $env:LOCALAPPDATA "Microsoft\Windows\Fonts") -replace "\\", "/"

$pixbufDir = Join-Path $Root "lib\gdk-pixbuf-2.0\2.10.0"
$cacheIn = Join-Path $pixbufDir "loaders.cache.in"
$cacheOut = Join-Path $pixbufDir "loaders.cache"
if (Test-Path $cacheIn) {
    $txt = [IO.File]::ReadAllText($cacheIn)
    $txt = $txt.Replace("@MW_HOME@", $posix)
    [IO.File]::WriteAllText($cacheOut, $txt, [Text.Encoding]::ASCII)
}

$fontDir = Join-Path $Root "etc\fonts"
$fontsIn = Join-Path $fontDir "fonts.conf.in"
$fontsOut = Join-Path $fontDir "fonts.conf"
if (Test-Path $fontsIn) {
    $txt = [IO.File]::ReadAllText($fontsIn)
    $txt = $txt.Replace("@MW_HOME@", $posix).Replace("@WIN_FONTS@", $winFonts).Replace("@WIN_USER_FONTS@", $userFonts)
    [IO.File]::WriteAllText($fontsOut, $txt, (New-Object Text.UTF8Encoding($false)))
}

[IO.File]::WriteAllText((Join-Path $Root ".mw-home"), $Root, [Text.Encoding]::ASCII)
