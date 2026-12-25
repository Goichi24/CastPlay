; CastPlay v1.6.3 — Wireless Screen Mirroring for Windows 11 — Offline Inno Setup Installer Script
; Installs to %LocalAppData%\Programs\CastPlay so future in-app auto-updates require zero UAC,
; while cleanly migrating & sweeping away legacy Program Files\CastPlay and Program Files\AirPlay Receiver
; and preserving %LocalAppData%\AirPlayReceiver\settings.json.

#define MyAppName "CastPlay"
#define MyAppVersion "1.6.3"
#define MyAppPublisher "By.Goichi24"
#define MyAppExeName "CastPlay.exe"

[Setup]
AppId={{8F6D7C3E-2A94-4C9B-9E15-31F8D7E4A6B2}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={localappdata}\Programs\{#MyAppName}
UsePreviousAppDir=no
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
OutputDir=..\releases
OutputBaseFilename=CastPlay-Setup-v1.6.3-Offline
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName} — Wireless Screen Mirroring for Windows 11
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a &Desktop shortcut"; GroupDescription: "Additional options:"
Name: "startup"; Description: "Start {#MyAppName} automatically when Windows starts (in System Tray)"; GroupDescription: "Additional options:"

[InstallDelete]
; Clean up ALL leftover v1.4.1 self-contained .NET 9 / WPF assemblies & locale folders on upgrade
; (Never touches unins000.* or %LocalAppData%\AirPlayReceiver\settings.json)
Type: files; Name: "{app}\*.dll"
Type: files; Name: "{app}\*.pdb"
Type: files; Name: "{app}\*.deps.json"
Type: files; Name: "{app}\*.runtimeconfig.json"
Type: files; Name: "{app}\AirPlayReceiver.exe"
Type: files; Name: "{app}\createdump.exe"
Type: filesandordirs; Name: "{app}\Assets"
Type: filesandordirs; Name: "{app}\runtimes"
Type: filesandordirs; Name: "{app}\cs"
Type: filesandordirs; Name: "{app}\de"
Type: filesandordirs; Name: "{app}\es"
Type: filesandordirs; Name: "{app}\fr"
Type: filesandordirs; Name: "{app}\it"
Type: filesandordirs; Name: "{app}\ja"
Type: filesandordirs; Name: "{app}\ko"
Type: filesandordirs; Name: "{app}\pl"
Type: filesandordirs; Name: "{app}\pt-BR"
Type: filesandordirs; Name: "{app}\ru"
Type: filesandordirs; Name: "{app}\tr"
Type: filesandordirs; Name: "{app}\zh-Hans"
Type: filesandordirs; Name: "{app}\zh-Hant"

[Files]
; Native Rust + wgpu Liquid Glass CastPlay executable
Source: "..\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
; Official CastPlay icon (used for Volume Mixer branding and shortcuts)
Source: "..\assets\icon.ico"; DestDir: "{app}\icons"; Flags: ignoreversion
; Bundled UxPlay + GStreamer D3D11 external Media Engine
Source: "..\publish\win-x64\engine\*"; DestDir: "{app}\engine"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\Uninstall {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "CastPlay"; ValueData: """{app}\{#MyAppExeName}"" --minimized"; Flags: uninsdeletevalue; Tasks: startup

[Run]
; Remove legacy v1.1.x startup entry and firewall rules cleanly on upgrade
Filename: "reg"; Parameters: "delete ""HKCU\Software\Microsoft\Windows\CurrentVersion\Run"" /v AirPlayReceiver /f"; Flags: runhidden
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""AirPlay Receiver TCP"""; Flags: runhidden; StatusMsg: "Configuring Windows Firewall..."
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""AirPlay Receiver UDP"""; Flags: runhidden
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""AirPlay Receiver mDNS"""; Flags: runhidden
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""AirPlay Receiver App"""; Flags: runhidden
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""AirPlay Receiver UxPlay"""; Flags: runhidden
; Configure Windows Firewall rules automatically for CastPlay (works on both Private & Public networks)
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""CastPlay TCP"""; Flags: runhidden
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""CastPlay UDP"""; Flags: runhidden
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""CastPlay mDNS"""; Flags: runhidden
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""CastPlay App"""; Flags: runhidden
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""CastPlay UxPlay"""; Flags: runhidden
Filename: "netsh"; Parameters: "advfirewall firewall add rule name=""CastPlay TCP"" dir=in action=allow protocol=TCP localport=7000-7005,7100 profile=any"; Flags: runhidden
Filename: "netsh"; Parameters: "advfirewall firewall add rule name=""CastPlay UDP"" dir=in action=allow protocol=UDP localport=6000-6005,7000-7005 profile=any"; Flags: runhidden
Filename: "netsh"; Parameters: "advfirewall firewall add rule name=""CastPlay mDNS"" dir=in action=allow protocol=UDP localport=5353 profile=any"; Flags: runhidden
Filename: "netsh"; Parameters: "advfirewall firewall add rule name=""CastPlay App"" dir=in action=allow program=""{app}\{#MyAppExeName}"" profile=any enable=yes"; Flags: runhidden
Filename: "netsh"; Parameters: "advfirewall firewall add rule name=""CastPlay UxPlay"" dir=in action=allow program=""{app}\engine\uxplay.exe"" profile=any enable=yes"; Flags: runhidden

; Refresh Windows Shell icon cache so Taskbar & Desktop shortcuts immediately show the updated icon
Filename: "ie4uinit.exe"; Parameters: "-show"; Flags: runhidden

; Option to launch app immediately after interactive setup finishes (as original non-elevated user)
Filename: "{app}\{#MyAppExeName}"; Description: "Launch {#MyAppName}"; Flags: nowait postinstall runasoriginaluser skipifsilent
; Auto-relaunch CastPlay immediately after /VERYSILENT auto-update (Seamless Auto-Updater, as original non-elevated user)
Filename: "{app}\{#MyAppExeName}"; Parameters: "--relaunch"; Flags: nowait runasoriginaluser skipifnotsilent

[UninstallRun]
; Stop running instances cleanly before uninstalling
Filename: "taskkill"; Parameters: "/F /IM CastPlay.exe"; Flags: runhidden; RunOnceId: "KillCastPlay"
Filename: "taskkill"; Parameters: "/F /IM AirPlayReceiver.exe"; Flags: runhidden; RunOnceId: "KillLegacyApp"
Filename: "taskkill"; Parameters: "/F /IM uxplay.exe"; Flags: runhidden; RunOnceId: "KillEngine"
; Remove startup registry entries if enabled from inside the app
Filename: "reg"; Parameters: "delete ""HKCU\Software\Microsoft\Windows\CurrentVersion\Run"" /v CastPlay /f"; Flags: runhidden; RunOnceId: "RemoveStartup"
Filename: "reg"; Parameters: "delete ""HKCU\Software\Microsoft\Windows\CurrentVersion\Run"" /v AirPlayReceiver /f"; Flags: runhidden; RunOnceId: "RemoveLegacyStartup"
; Remove Windows Firewall rules cleanly
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""CastPlay TCP"""; Flags: runhidden; RunOnceId: "DelFwTcp"
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""CastPlay UDP"""; Flags: runhidden; RunOnceId: "DelFwUdp"
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""CastPlay mDNS"""; Flags: runhidden; RunOnceId: "DelFwMdns"
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""CastPlay App"""; Flags: runhidden; RunOnceId: "DelFwApp"
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""CastPlay UxPlay"""; Flags: runhidden; RunOnceId: "DelFwUxPlay"

[Code]
procedure RemoveLegacyDir(const LegacyDir, TargetDir: String);
begin
  if (CompareText(LegacyDir, TargetDir) <> 0) and DirExists(LegacyDir) then
  begin
    DelTree(LegacyDir, True, True, True);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ResultCode: Integer;
  TargetDir: String;
begin
  // Gracefully terminate any running CastPlay / legacy AirPlayReceiver / uxplay instances
  // before overwriting binaries so upgrading from older versions never hits locked-file errors.
  Exec('taskkill.exe', '/F /IM CastPlay.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec('taskkill.exe', '/F /IM AirPlayReceiver.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec('taskkill.exe', '/F /IM uxplay.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Sleep(350);

  // Clean up legacy Program Files installs (CastPlay & AirPlay Receiver) when migrating to
  // %LocalAppData%\Programs\CastPlay, while preserving %LocalAppData%\AirPlayReceiver\settings.json.
  TargetDir := ExpandConstant('{app}');
  RemoveLegacyDir(ExpandConstant('{autopf}\{#MyAppName}'), TargetDir);
  RemoveLegacyDir(ExpandConstant('{autopf}\AirPlay Receiver'), TargetDir);

  Result := '';
end;
