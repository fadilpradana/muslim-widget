; Inno Setup installer untuk Muslim Widget (Windows x64, per-user).
; Dibangun oleh packaging/windows/make-installer.ps1 atau langsung:
;   ISCC.exe /DAppVersion=0.2.0 /DStageDir=C:\path\dist\muslim-widget-windows /DOutputDir=C:\path\dist packaging\windows\muslim-widget.iss

#ifndef AppVersion
  #define AppVersion "0.2.0"
#endif
#ifndef StageDir
  #define StageDir "..\..\dist\muslim-widget-windows"
#endif
#ifndef OutputDir
  #define OutputDir "..\..\dist"
#endif

[Setup]
AppId={{D3E6A8F2-5B41-4C77-9A0E-7F2C1B8D6E34}
AppName=Muslim Widget
AppVersion={#AppVersion}
AppVerName=Muslim Widget {#AppVersion}
AppPublisher=fadilpradana
AppPublisherURL=https://github.com/fadilpradana/muslim-widget
AppSupportURL=https://github.com/fadilpradana/muslim-widget
AppUpdatesURL=https://github.com/fadilpradana/muslim-widget/releases/latest
DefaultDirName={localappdata}\Programs\MuslimWidget
DefaultGroupName=Muslim Widget
DisableProgramGroupPage=yes
DisableWelcomePage=no
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir={#OutputDir}
OutputBaseFilename=muslim-widget-setup-x86_64
SetupIconFile={#StageDir}\muslim-widget.ico
UninstallDisplayIcon={app}\muslim-widget.ico
Compression=lzma2/max
SolidCompression=yes
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
MinVersion=10.0
VersionInfoVersion={#AppVersion}.0
VersionInfoProductName=Muslim Widget
VersionInfoDescription=Muslim Widget — installer

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "autostart"; Description: "Jalankan widget otomatis saat login Windows"

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{userprograms}\Muslim Widget"; Filename: "{sys}\wscript.exe"; Parameters: """{app}\launch.vbs"" --settings"; WorkingDir: "{app}"; IconFilename: "{app}\muslim-widget.ico"; Comment: "Muslim Widget — Pengaturan"
Name: "{userstartup}\Muslim Widget"; Filename: "{sys}\wscript.exe"; Parameters: """{app}\launch.vbs"""; WorkingDir: "{app}"; IconFilename: "{app}\muslim-widget.ico"; Comment: "Muslim Widget — widget jadwal salat"; Tasks: autostart
Name: "{userdesktop}\Muslim Widget"; Filename: "{sys}\wscript.exe"; Parameters: """{app}\launch.vbs"" --settings"; WorkingDir: "{app}"; IconFilename: "{app}\muslim-widget.ico"; Comment: "Muslim Widget — Pengaturan"; Tasks: desktopicon

[Run]
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\setup-runtime.ps1"" -Root ""{app}"""; Flags: runhidden waituntilterminated; StatusMsg: "Menyiapkan runtime Muslim Widget..."
Filename: "{sys}\wscript.exe"; Parameters: """{app}\launch.vbs"""; Description: "Jalankan Muslim Widget sekarang"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/IM muslim-widget.exe /F"; Flags: runhidden; RunOnceId: "StopMuslimWidget"

[UninstallDelete]
Type: files; Name: "{app}\.mw-home"
Type: files; Name: "{app}\lib\gdk-pixbuf-2.0\2.10.0\loaders.cache"
Type: files; Name: "{app}\etc\fonts\fonts.conf"
Type: filesandordirs; Name: "{app}\fontconfig-cache"
