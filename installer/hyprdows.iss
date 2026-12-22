; Hyprdows-Setup.exe: for the current user, without administrator rights. Built by installer\build.ps1 with Inno Setup 6.
#define App "..\dist\Hyprdows"
#define Ver GetVersionNumbersString(App + "\Hyprdows.exe")
#define Ver Copy(Ver, 1, RPos(".", Ver) - 1)

[Setup]
AppId=Hyprdows
AppName=Hyprdows
AppVersion={#Ver}
AppVerName=Hyprdows {#Ver}
AppPublisher=rafiferdos
AppPublisherURL=https://github.com/rafiferdos/hyprdows
AppSupportURL=https://github.com/rafiferdos/hyprdows/issues
VersionInfoVersion={#Ver}
PrivilegesRequired=lowest
MinVersion=10.0.26100
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; the folder of every earlier version, so an update replaces it
DefaultDirName={localappdata}\Hyprdows
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableWelcomePage=no
CloseApplications=no
OutputDir=..\dist
OutputBaseFilename=Hyprdows-Setup
SetupIconFile=..\app\Assets\Hyprdows.ico
UninstallDisplayIcon={app}\Hyprdows.exe
WizardStyle=modern dynamic
WizardImageFile=side.png
WizardImageFileDynamicDark=side.png
WizardSmallImageFile=..\docs\img\icon.png
WizardSmallImageFileDynamicDark=..\docs\img\icon.png
Compression=lzma2/max
SolidCompression=yes

[Messages]
WelcomeLabel2=This installs [name/ver] for you. No administrator rights are needed.%n%nIf you have an older version it is replaced, and your settings are kept.
FinishedLabel=Hyprdows is running. Press Win+2 to go to your second desktop. You find it in the tray, next to the clock.
WinVersionTooLowError=Hyprdows needs Windows 11 24H2 or newer.

[InstallDelete]
; parts of an older version that this one no longer has
; (folders too: setup only removes a folder later on if it made it)
Type: filesandordirs; Name: "{app}\*"; Check: IsOurs
; version 1 (AutoHotkey) would fight the new engine for Win+N
Type: files; Name: "{userstartup}\hyprdows.lnk"
Type: files; Name: "{userstartup}\windesk.lnk"

[Files]
Source: "{#App}\*"; DestDir: "{app}"; Excludes: "*.log,*.pdb"; Flags: recursesubdirs ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Hyprdows"; Filename: "{app}\Hyprdows.exe"; WorkingDir: "{app}"

[Registry]
; the entry of installations made with install.ps1
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Uninstall\Hyprdows"; Flags: deletekey dontcreatekey
; written by the engine, taken away with it
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "Hyprdows"; Flags: uninsdeletevalue dontcreatekey

[Run]
Filename: "{app}\hyprdows-engine.exe"; Flags: nowait
Filename: "{app}\Hyprdows.exe"; Description: "Open Hyprdows"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; puts the taskbar and Alt+Tab options of Windows back as they were before Hyprland style
Filename: "{app}\hyprdows-engine.exe"; Parameters: "--restore-taskbar"; RunOnceId: "taskbar"; Flags: runhidden

[UninstallDelete]
Type: files; Name: "{app}\*.log"
Type: dirifempty; Name: "{app}"

[Code]
// only ever empty a folder that holds Hyprdows, whatever was passed on the command line
function IsOurs: Boolean;
begin
  Result := FileExists(ExpandConstant('{app}\Hyprdows.exe')) and FileExists(ExpandConstant('{app}\hyprdows-engine.exe'));
end;

procedure StopHyprdows;
var Code: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM hyprdows-engine.exe /IM Hyprdows.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Sleep(600);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopHyprdows;
  Result := '';
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step = usUninstall then StopHyprdows;
end;
