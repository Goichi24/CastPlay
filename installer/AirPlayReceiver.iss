; AirPlay Receiver for Windows 11 — Inno Setup Installer Script

#define MyAppName "AirPlay Receiver"
#define MyAppVersion "1.0.0"
#define MyAppPublisher "AirPlay Receiver for Windows"
#define MyAppExeName "AirPlayReceiver.exe"

[Setup]
AppId={{8F6D7C3E-2A94-4C9B-9E15-31F8D7E4A6B2}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
OutputDir=output
OutputBaseFilename=AirPlayReceiver-Setup
SetupIconFile=..\Assets\app.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName} for Windows 11
Compression=lzma2/fast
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

[Files]
Source: "..\publish\win-x64\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\Uninstall {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "AirPlayReceiver"; ValueData: """{app}\{#MyAppExeName}"" --minimized"; Flags: uninsdeletevalue; Tasks: startup

[Run]
; Configure Windows Firewall rules automatically for AirPlay (works on both Private & Public networks)
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""AirPlay Receiver TCP"""; Flags: runhidden; StatusMsg: "Configuring Windows Firewall..."
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""AirPlay Receiver UDP"""; Flags: runhidden
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""AirPlay Receiver mDNS"""; Flags: runhidden
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""AirPlay Receiver App"""; Flags: runhidden
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""AirPlay Receiver UxPlay"""; Flags: runhidden
Filename: "netsh"; Parameters: "advfirewall firewall add rule name=""AirPlay Receiver TCP"" dir=in action=allow protocol=TCP localport=7000-7005,7100 profile=any"; Flags: runhidden
Filename: "netsh"; Parameters: "advfirewall firewall add rule name=""AirPlay Receiver UDP"" dir=in action=allow protocol=UDP localport=6000-6005,7000-7005 profile=any"; Flags: runhidden
Filename: "netsh"; Parameters: "advfirewall firewall add rule name=""AirPlay Receiver mDNS"" dir=in action=allow protocol=UDP localport=5353 profile=any"; Flags: runhidden
Filename: "netsh"; Parameters: "advfirewall firewall add rule name=""AirPlay Receiver App"" dir=in action=allow program=""{app}\{#MyAppExeName}"" profile=any enable=yes"; Flags: runhidden
Filename: "netsh"; Parameters: "advfirewall firewall add rule name=""AirPlay Receiver UxPlay"" dir=in action=allow program=""{app}\engine\uxplay.exe"" profile=any enable=yes"; Flags: runhidden

; Option to launch app immediately after setup finishes
Filename: "{app}\{#MyAppExeName}"; Description: "Launch {#MyAppName}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; Stop running instances cleanly before uninstalling
Filename: "taskkill"; Parameters: "/F /IM AirPlayReceiver.exe"; Flags: runhidden; RunOnceId: "KillApp"
Filename: "taskkill"; Parameters: "/F /IM uxplay.exe"; Flags: runhidden; RunOnceId: "KillEngine"
; Remove startup registry entry if enabled from inside the app
Filename: "reg"; Parameters: "delete ""HKCU\Software\Microsoft\Windows\CurrentVersion\Run"" /v AirPlayReceiver /f"; Flags: runhidden; RunOnceId: "RemoveStartup"
; Remove Windows Firewall rules cleanly
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""AirPlay Receiver TCP"""; Flags: runhidden; RunOnceId: "DelFwTcp"
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""AirPlay Receiver UDP"""; Flags: runhidden; RunOnceId: "DelFwUdp"
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""AirPlay Receiver mDNS"""; Flags: runhidden; RunOnceId: "DelFwMdns"
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""AirPlay Receiver App"""; Flags: runhidden; RunOnceId: "DelFwApp"
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""AirPlay Receiver UxPlay"""; Flags: runhidden; RunOnceId: "DelFwUxPlay"

