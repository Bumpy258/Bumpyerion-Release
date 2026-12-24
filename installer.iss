; Inno Setup script for Ferrox. Build with build-installer.ps1
#define AppName "Ferrox"
#define AppVersion "0.2.0"
#define AppExe "ferrox.exe"

[Setup]
AppId={{CC509126-6E55-4CCA-B3A6-1E50DBFA4151}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=Ferrox
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
UninstallDisplayIcon={app}\{#AppExe}
SetupIconFile=assets\ferrox.ico
OutputDir=installer
OutputBaseFilename=Ferrox-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesInstallIn64BitMode=x64compatible
; Installs for the current user by default (no admin needed); the user can
; choose "all users" in the first dialog.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
DisableProgramGroupPage=yes

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop shortcut"; GroupDescription: "Shortcuts:"
Name: "startmenuicon"; Description: "Create a &Start menu shortcut"; GroupDescription: "Shortcuts:"

[Files]
Source: "target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: startmenuicon

[Registry]
; Lets Windows list Ferrox under Settings > Default apps, so links from other apps can open here.
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ferrox"; ValueType: string; ValueData: "Ferrox"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ferrox\DefaultIcon"; ValueType: string; ValueData: "{app}\{#AppExe},0"
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ferrox\shell\open\command"; ValueType: string; ValueData: """{app}\{#AppExe}"""
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ferrox\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Ferrox"
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ferrox\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Ferrox web browser"
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ferrox\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: "{app}\{#AppExe},0"
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ferrox\Capabilities\URLAssociations"; ValueType: string; ValueName: "http"; ValueData: "FerroxURL"
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ferrox\Capabilities\URLAssociations"; ValueType: string; ValueName: "https"; ValueData: "FerroxURL"
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ferrox\Capabilities\FileAssociations"; ValueType: string; ValueName: ".htm"; ValueData: "FerroxHTML"
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ferrox\Capabilities\FileAssociations"; ValueType: string; ValueName: ".html"; ValueData: "FerroxHTML"
Root: HKA; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Ferrox"; ValueData: "Software\Clients\StartMenuInternet\Ferrox\Capabilities"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\FerroxURL"; ValueType: string; ValueData: "Ferrox URL"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\FerroxURL"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\FerroxURL\DefaultIcon"; ValueType: string; ValueData: "{app}\{#AppExe},0"
Root: HKA; Subkey: "Software\Classes\FerroxURL\shell\open\command"; ValueType: string; ValueData: """{app}\{#AppExe}"" ""%1"""
Root: HKA; Subkey: "Software\Classes\FerroxHTML"; ValueType: string; ValueData: "Ferrox HTML Document"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\FerroxHTML\DefaultIcon"; ValueType: string; ValueData: "{app}\{#AppExe},0"
Root: HKA; Subkey: "Software\Classes\FerroxHTML\shell\open\command"; ValueType: string; ValueData: """{app}\{#AppExe}"" ""%1"""

[Run]
Filename: "{app}\{#AppExe}"; Description: "Launch {#AppName}"; Flags: nowait postinstall skipifsilent
