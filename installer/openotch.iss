; Openotch per-user installer script (Inno Setup 6).
; Build from app\ with installer\build-installer.ps1, or directly:
;   ISCC.exe /Qp installer\openotch.iss

#define MyAppName "Openotch"
#define MyAppVersion "0.1.0"
#define MyAppPublisher "Openotch contributors"
#define MyAppExeName "Openotch.exe"

[Setup]
; Stable application identity used for upgrades and uninstall.
AppId={{1B068DF8-2583-4F50-9F5F-60233D147185}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={localappdata}\Programs\Openotch
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.19041
OutputDir=..\dist
OutputBaseFilename=Openotch-Setup-{#MyAppVersion}
SetupIconFile=..\apps\openotch\openotch.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
SetupLogging=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
; Static-CRT release build: one executable, no VC runtime DLLs required.
Source: "..\dist\Openotch.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\apps\openotch\openotch.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\openotch.ico"; Comment: "Openotch notch overlay"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\openotch.ico"; Tasks: desktopicon; Comment: "Openotch notch overlay"

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#MyAppName}}"; Flags: nowait postinstall skipifsilent unchecked

[UninstallRun]
; Restore the native Windows taskbar before Openotch.exe is removed.
Filename: "{app}\{#MyAppExeName}"; Parameters: "--restore-taskbar"; Flags: runhidden; RunOnceId: "RestoreTaskbar"

[Code]
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  OldExe: String;
  ResultCode: Integer;
begin
  Result := '';
  OldExe := ExpandConstant('{app}\Openotch.exe');
  if FileExists(OldExe) then
  begin
    { Upgrade: reveal the native taskbar before the old binary is replaced.
      --restore-taskbar exits promptly after at most three short retries. }
    if not Exec(OldExe, '--restore-taskbar', ExpandConstant('{app}'), SW_HIDE, ewWaitUntilTerminated, ResultCode) then
      Log('Openotch: could not run --restore-taskbar before replacing the old binary.');
  end;
end;
