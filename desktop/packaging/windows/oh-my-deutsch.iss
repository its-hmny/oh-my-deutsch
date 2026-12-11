; The Windows installer, built with Inno Setup 6 (https://jrsoftware.org/isinfo.php).
; desktop/scripts/package-windows.ps1 runs it as
;   ISCC.exe /DAppVersion=X.Y.Z /DSourceExe=<path to oh-my-deutsch.exe> /DOutputDir=<dist> oh-my-deutsch.iss
; Relative paths below are from this folder.

#ifndef AppVersion
  #error Pass /DAppVersion=X.Y.Z (desktop/scripts/package-windows.ps1 does)
#endif
#ifndef SourceExe
  #error Pass /DSourceExe=<path to oh-my-deutsch.exe>
#endif
#ifndef OutputDir
  #define OutputDir "..\..\..\dist"
#endif

#define AppName "Oh My Deutsch"
#define AppExe "oh-my-deutsch.exe"
; The app's identity everywhere (macOS bundle id, Linux app id, Windows taskbar grouping).
#define AppIdentity "dev.hmny.oh-my-deutsch"
#define RepoUrl "https://github.com/its-hmny/oh-my-deutsch"

[Setup]
; Never change AppId: Windows finds the installed copy (upgrades, the uninstall entry) by it.
AppId={#AppIdentity}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=Enea Guidi
AppPublisherURL={#RepoUrl}
AppSupportURL={#RepoUrl}/issues
AppUpdatesURL={#RepoUrl}/releases
AppCopyright=Copyright (c) 2026 Enea Guidi
VersionInfoVersion={#AppVersion}
; Per user by default, so installing needs no administrator prompt; the first page offers all users.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
DefaultDirName={autopf}\{#AppName}
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir={#OutputDir}
OutputBaseFilename=oh-my-deutsch-{#AppVersion}-windows-x64-setup
SetupIconFile=oh-my-deutsch.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "{#AppExe}"; Flags: ignoreversion
Source: "..\..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
; The same AppUserModelID the app sets at startup, so a pinned shortcut and the window share a taskbar button.
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"; AppUserModelID: "{#AppIdentity}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; AppUserModelID: "{#AppIdentity}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent

; Uninstalling leaves the progress in %APPDATA%\oh-my-deutsch on purpose: it survives a reinstall.
