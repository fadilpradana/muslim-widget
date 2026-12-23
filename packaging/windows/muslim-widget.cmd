@echo off
setlocal EnableExtensions
set "MW_HOME=%~dp0"
if "%MW_HOME:~-1%"=="\" set "MW_HOME=%MW_HOME:~0,-1%"
set "PATH=%MW_HOME%\bin;%PATH%"
set "GTK_DATA_PREFIX=%MW_HOME%"
set "GTK_EXE_PREFIX=%MW_HOME%"
set "XDG_DATA_DIRS=%MW_HOME%\share"
set "GSETTINGS_SCHEMA_DIR=%MW_HOME%\share\glib-2.0\schemas"
set "GDK_PIXBUF_MODULE_FILE=%MW_HOME%\lib\gdk-pixbuf-2.0\2.10.0\loaders.cache"
set "GDK_PIXBUF_MODULEDIR=%MW_HOME%\lib\gdk-pixbuf-2.0\2.10.0\loaders"
set "FONTCONFIG_FILE=%MW_HOME%\etc\fonts\fonts.conf"

if not exist "%MW_HOME%\.mw-home" goto :setup
set "MW_OLDHOME="
set /p MW_OLDHOME=<"%MW_HOME%\.mw-home"
if /i not "%MW_OLDHOME%"=="%MW_HOME%" goto :setup
if not exist "%MW_HOME%\lib\gdk-pixbuf-2.0\2.10.0\loaders.cache" goto :setup
if not exist "%MW_HOME%\etc\fonts\fonts.conf" goto :setup
goto :run

:setup
if exist "%MW_HOME%\setup-runtime.ps1" powershell -NoProfile -ExecutionPolicy Bypass -File "%MW_HOME%\setup-runtime.ps1" -Root "%MW_HOME%" >nul 2>&1

:run
"%MW_HOME%\bin\muslim-widget.exe" %*
exit /b %ERRORLEVEL%
