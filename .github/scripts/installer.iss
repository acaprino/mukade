; The installer of a release, shared by Shinatama, Mukade, Xiox and Muro: the same file in each. Every file of release\
; (release\installer\ aside) goes into the install folder, for the current user (no administrator rights: the programs
; write their data beside them, which a folder of Program Files would refuse). The uninstaller removes the files it
; installed and nothing else, so what a program made beside them (its data, logs, the webview's cache) stays.
; Before an upgrade and before an uninstall, a background service the install folder runs is stopped with its own
; command ([Code], StopServices): Restart Manager closes windows, not a service with none.
; .github\scripts\build.mjs builds it with Inno Setup 6 into release\installer\<App>-<Version>-setup.exe:
;   ISCC /DApp=<name> /DVersion=<x.y.z> /DExe=<main program> /DSource=<release folder> /O<output folder> installer.iss

#ifndef App
  #error App is missing: /DApp=<name>
#endif
#ifndef Version
  #error Version is missing: /DVersion=<x.y.z>
#endif
#ifndef Exe
  #error Exe is missing: /DExe=<main program>
#endif
#ifndef Source
  #error Source is missing: /DSource=<release folder>
#endif

[Setup]
; One id per app, never changed: a new version installs over the old one, in its folder.
AppId=acaprino.{#App}
AppName={#App}
AppVersion={#Version}
AppVerName={#App} {#Version}
AppPublisher=Alfio Caprino
PrivilegesRequired=lowest
DefaultDirName={autopf}\{#App}
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputBaseFilename={#App}-{#Version}-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\{#Exe}
; A program of the install folder still running is closed (Restart Manager) before its files are replaced.
CloseApplications=yes
RestartApplications=no

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#Source}\*"; Excludes: "\installer\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\{#App}"; Filename: "{app}\{#Exe}"
Name: "{autodesktop}\{#App}"; Filename: "{app}\{#Exe}"; Tasks: desktopicon

[Run]
; shellexec: a program that asks for administrator rights starts through UAC.
Filename: "{app}\{#Exe}"; Description: "{cm:LaunchProgram,{#App}}"; Flags: nowait postinstall skipifsilent shellexec

[Code]
// A service an app of the suite leaves running holds its program and its database open: an upgrade would find the
// files in use, an uninstall would leave them. Each one is stopped with the command of the version installed, which
// waits until the process has gone. Nothing is run for an app that has no such program in its folder.
procedure StopService(const Program_, Params: String);
var
  Code: Integer;
begin
  if not FileExists(ExpandConstant('{app}\') + Program_) then Exit;
  if Exec(ExpandConstant('{app}\') + Program_, Params, ExpandConstant('{app}'), SW_HIDE, ewWaitUntilTerminated, Code) then
    Log(Format('%s %s: exit code %d', [Program_, Params, Code]))
  else
    Log(Format('%s %s did not start: %s', [Program_, Params, SysErrorMessage(Code)]));
end;

procedure StopServices();
begin
  // Mukade's chat service: mukade-chat.exe since 0.1.7, mukade.exe before it (its chat stop hands over too).
  if FileExists(ExpandConstant('{app}\mukade-chat.exe')) then
    StopService('mukade-chat.exe', 'stop')
  else
    StopService('mukade.exe', 'chat stop');
end;

// A failed stop does not stop the setup: Restart Manager (CloseApplications) then tries to close what holds the files.
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopServices();
  Result := '';
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then StopServices();
end;
