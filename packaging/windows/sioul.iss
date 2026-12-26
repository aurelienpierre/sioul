; Inno Setup script for Sioul on Windows.
;
; Before: cargo build --release -p sioul-app -p sioul-cli (MSVC, Qt 6 from Qt's
; installer), then gather Qt beside the program:
;   windeployqt --release --qmldir crates\sioul-app\qml --qmldir crates\sioul-app\qml-desktop target\release\sioul-app.exe
; Then: iscc packaging\windows\sioul.iss
;
; Attachments are checked by Windows' own antivirus (Microsoft Defender, or the
; one installed) through AMSI, else Windows' attachment service: nothing more to
; install. Passwords go to the Credential Manager.

; The version: the packages' workflow gives it (/DVersion=..., from the tag or
; Cargo.toml); this one only when the installer is built by hand.
#ifndef Version
  #define Version "0.0.5"
#endif

[Setup]
AppId={{6A3F2C1E-5D4B-4E8A-9C7F-2B1D0E9F8A31}
AppName=Sioul
AppVersion={#Version}
AppPublisher=Aurélien Pierre
AppPublisherURL=https://sioul.aurelienpierre.com/
AppSupportURL=https://github.com/aurelienpierre/sioul/issues
AppUpdatesURL=https://github.com/aurelienpierre/sioul/releases
AppCopyright=Copyright © 2026 Aurélien Pierre. GPL-3.0-or-later.
AppComments=Admin that adapts to you: mail, tasks and everyday admin, planned around you
VersionInfoVersion={#Version}
VersionInfoProductName=Sioul
VersionInfoProductVersion={#Version}
VersionInfoCompany=Aurélien Pierre
VersionInfoDescription=Sioul installer
VersionInfoCopyright=Copyright © 2026 Aurélien Pierre
DefaultDirName={autopf}\Sioul
DefaultGroupName=Sioul
LicenseFile=..\..\LICENSE
OutputBaseFilename=sioul-{#Version}-setup
Compression=lzma2
SolidCompression=yes
PrivilegesRequired=lowest
ArchitecturesInstallIn64BitMode=x64compatible
; Sioul's own icon (tools/make-icons.py): the installer's, and the shortcuts'.
SetupIconFile=sioul.ico
UninstallDisplayIcon={app}\sioul.ico

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "french"; MessagesFile: "compiler:Languages\French.isl"

[Files]
; The program, the command line, and everything windeployqt gathered beside them.
Source: "..\..\target\release\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion; Excludes: "*.pdb,*.d,build\*,deps\*,incremental\*,.fingerprint\*,examples\*"
Source: "sioul.ico"; DestDir: "{app}"; Flags: ignoreversion
; The works of others inside the programs, with their licences (NOTICES.md).
Source: "..\..\NOTICES.md"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\..\crates\sioul-core\data\fonts\LICENSE-Liberation"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\..\crates\sioul-core\data\LICENSE-iso-codes"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\..\crates\sioul-app\fonts\LICENSE-DejaVu"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\..\crates\sioul-app\fonts\LICENSE-NotoEmoji"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\..\crates\sioul-app\fonts\LICENSE-AtkinsonHyperlegibleNext"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\..\crates\sioul-app\fonts\LICENSE-OpenDyslexic"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\..\third_party\zxing-cpp\LICENSE-zxing-cpp"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\..\crates\sioul-app\icons\COPYING-ICONS"; DestDir: "{app}\licenses"; Flags: ignoreversion

[Icons]
Name: "{group}\Sioul"; Filename: "{app}\sioul-app.exe"; IconFilename: "{app}\sioul.ico"
Name: "{autodesktop}\Sioul"; Filename: "{app}\sioul-app.exe"; IconFilename: "{app}\sioul.ico"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

; Windows Error Reporting is left on for Sioul's two programs since 0.2.6, so
; that a hang or a crash leaves Windows' own report (its reports hold no heap:
; crates/sioul-core/src/coredump.rs). The exclusion an older installer wrote
; in your part of the registry is taken away.
[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\Windows Error Reporting\ExcludedApplications"; ValueType: none; ValueName: "sioul-app.exe"; Flags: deletevalue
Root: HKCU; Subkey: "Software\Microsoft\Windows\Windows Error Reporting\ExcludedApplications"; ValueType: none; ValueName: "sioul.exe"; Flags: deletevalue

[Run]
Filename: "{app}\sioul-app.exe"; Description: "{cm:LaunchProgram,Sioul}"; Flags: nowait postinstall skipifsilent
