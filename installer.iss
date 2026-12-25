; Inno Setup script for Bumpyerion, called Ferrox before v0.2.0.28. The program file, the registry keys and the
; name of this installer keep the old name, so updates, logins and the default browser choice live on.
; Build with build-installer.ps1
#define AppName "Bumpyerion"
#define AppVersion "0.2.0"
#define AppExe "ferrox.exe"

[Setup]
AppId={{CC509126-6E55-4CCA-B3A6-1E50DBFA4151}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=Bumpy258
DefaultDirName={code:AppFolder}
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
; Tells Windows to look at the icons again: without it the old one stays on the desktop and the taskbar.
ChangesAssociations=yes

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop shortcut"; GroupDescription: "Shortcuts:"
Name: "startmenuicon"; Description: "Create a &Start menu shortcut"; GroupDescription: "Shortcuts:"

[Files]
Source: "target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "assets\ferrox.ico"; DestDir: "{app}"; DestName: "bumpyerion.ico"; Flags: ignoreversion

[Icons]
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; IconFilename: "{app}\bumpyerion.ico"; Tasks: desktopicon
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"; IconFilename: "{app}\bumpyerion.ico"; Tasks: startmenuicon

[InstallDelete]
Type: files; Name: "{autodesktop}\Ferrox.lnk"
Type: files; Name: "{autoprograms}\Ferrox.lnk"

[Registry]
; Lets Windows list Bumpyerion under Settings > Default apps, so links from other apps can open here.
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ferrox"; ValueType: string; ValueData: "{#AppName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ferrox\DefaultIcon"; ValueType: string; ValueData: "{app}\bumpyerion.ico"
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ferrox\shell\open\command"; ValueType: string; ValueData: """{app}\{#AppExe}"""
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ferrox\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "{#AppName}"
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ferrox\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "{#AppName} web browser"
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ferrox\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: "{app}\bumpyerion.ico"
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ferrox\Capabilities\URLAssociations"; ValueType: string; ValueName: "http"; ValueData: "FerroxURL"
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ferrox\Capabilities\URLAssociations"; ValueType: string; ValueName: "https"; ValueData: "FerroxURL"
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ferrox\Capabilities\FileAssociations"; ValueType: string; ValueName: ".htm"; ValueData: "FerroxHTML"
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\Ferrox\Capabilities\FileAssociations"; ValueType: string; ValueName: ".html"; ValueData: "FerroxHTML"
Root: HKA; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Ferrox"; ValueData: "Software\Clients\StartMenuInternet\Ferrox\Capabilities"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\FerroxURL"; ValueType: string; ValueData: "{#AppName} URL"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\FerroxURL"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\FerroxURL\DefaultIcon"; ValueType: string; ValueData: "{app}\bumpyerion.ico"
Root: HKA; Subkey: "Software\Classes\FerroxURL\shell\open\command"; ValueType: string; ValueData: """{app}\{#AppExe}"" ""%1"""
Root: HKA; Subkey: "Software\Classes\FerroxHTML"; ValueType: string; ValueData: "{#AppName} HTML Document"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\FerroxHTML\DefaultIcon"; ValueType: string; ValueData: "{app}\bumpyerion.ico"
Root: HKA; Subkey: "Software\Classes\FerroxHTML\shell\open\command"; ValueType: string; ValueData: """{app}\{#AppExe}"" ""%1"""

[Run]
Filename: "{app}\{#AppExe}"; Description: "Launch {#AppName}"; Flags: nowait postinstall skipifsilent

[Code]
{ The web engine keeps logins in a folder beside the program. Ferrox may be uninstalled, with that folder still there. }
function AppFolder(Param: String): String;
begin
  Result := ExpandConstant('{autopf}\Ferrox');
  if not DirExists(Result + '\ferrox.exe.WebView2') then
    Result := ExpandConstant('{autopf}\{#AppName}');
end;
