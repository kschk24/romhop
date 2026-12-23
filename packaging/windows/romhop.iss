; Build: iscc packaging\windows\romhop.iss, with ROMHOP_VERSION set and romhop.exe and romhop.com in
; packaging\dist\romhop.
; Own parameters, used by the updater in romhop-core: /WAITPID=<pid> waits for that process to exit before
; anything is replaced, /REOPEN=1 starts the app afterwards, whether the update worked or not.
; Per-user install to %LOCALAPPDATA%\Programs\romhop (no admin -> writable, so
; self-update needs no elevation).
#define MyVersion GetEnv("ROMHOP_VERSION")

[Setup]
AppName=RomHop
; Without AppVerName, Inno's uninstall DisplayName defaults to
; "RomHop version {AppVersion}" -> version leaks into the program name in
; Installed Apps. Pin it to the clean product name; AppVersion still feeds the
; separate DisplayVersion (version column).
AppVerName=RomHop
AppVersion={#MyVersion}
AppPublisher=romhop
AppId={{9A469421-551F-4086-B920-5C6C80AB5C9D}
DefaultDirName={localappdata}\Programs\romhop
DefaultGroupName=RomHop
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
; Paths below are relative to this .iss file (packaging\windows\).
OutputDir=..\dist
OutputBaseFilename=romhop-setup-{#MyVersion}
SetupIconFile=..\..\docs\design\icon.ico
UninstallDisplayIcon={app}\romhop.exe
Compression=lzma2
SolidCompression=yes
; v0.1.4 waits for this installer while it is still running, so it must not be closed. PrepareToInstall
; moves its program aside instead.
CloseApplications=no
; {app} goes on the per-user PATH so `romhop <command>` works from a shell (romhop.com).
ChangesEnvironment=yes
; Makes Explorer reload its icons: v0.1.4 had another one at the same path.
ChangesAssociations=yes

[Dirs]
; Without the flag a folder that already existed before the install would stay behind, empty.
Name: "{app}"; Flags: uninsalwaysuninstall

[Files]
Source: "..\dist\romhop\romhop.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\romhop\romhop.com"; DestDir: "{app}"; Flags: ignoreversion
; Licenses of the bundled fonts (JetBrains Mono and IBM Plex Sans, SIL OFL 1.1).
Source: "..\..\crates\romhop-gui\assets\fonts\OFL.txt"; DestDir: "{app}\licenses"; DestName: "JetBrainsMono-OFL.txt"; Flags: ignoreversion
Source: "..\..\crates\romhop-gui\assets\fonts\IBMPlexSans-OFL.txt"; DestDir: "{app}\licenses"; DestName: "IBMPlexSans-OFL.txt"; Flags: ignoreversion

[Registry]
; Append {app} to the user PATH (HKCU, no admin). Removed on uninstall.
Root: HKCU; Subkey: "Environment"; ValueType: expandsz; ValueName: "Path"; \
  ValueData: "{olddata};{app}"; Check: NeedsAddPath(ExpandConstant('{app}'))
; Written by the app (start on login, name in notifications); listed here only to be removed with it.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "RomHop"; \
  Flags: dontcreatekey uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\romhop"; ValueType: none; Flags: dontcreatekey uninsdeletekey

[UninstallDelete]
Type: files; Name: "{app}\romhop.exe.old"
Type: files; Name: "{app}\romhop.com.old"
Type: filesandordirs; Name: "{app}\_internal"

[Icons]
Name: "{group}\RomHop"; Filename: "{app}\romhop.exe"
Name: "{userdesktop}\RomHop"; Filename: "{app}\romhop.exe"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional icons:"; Flags: unchecked

[Run]
Filename: "{app}\romhop.exe"; Description: "Launch RomHop"; Flags: nowait postinstall skipifsilent

[Code]
function OpenProcess(Access: DWORD; Inherit: BOOL; Pid: DWORD): THandle;
  external 'OpenProcess@kernel32.dll stdcall';
function WaitForSingleObject(Handle: THandle; Milliseconds: DWORD): DWORD;
  external 'WaitForSingleObject@kernel32.dll stdcall';
function CloseHandle(Handle: THandle): BOOL;
  external 'CloseHandle@kernel32.dll stdcall';

var
  // Set once the install folder is known.
  AppDir: string;

procedure WaitForApp;
var
  Handle: THandle;
begin
  // $100000 = SYNCHRONIZE. No handle: the process is already gone.
  Handle := OpenProcess($100000, False, StrToIntDef(ExpandConstant('{param:WAITPID|0}'), 0));
  if Handle = 0 then
    exit;
  if WaitForSingleObject(Handle, 60000) <> 0 then
    Log('The app is still running; its program is moved aside.');
  CloseHandle(Handle);
end;

// A running program cannot be overwritten, but it can be renamed.
procedure MoveAside(Name: string);
begin
  DeleteFile(Name + '.old');
  if FileExists(Name) and not RenameFile(Name, Name + '.old') then
    Log('Cannot move aside: ' + Name);
end;

procedure PutBack(Name: string);
begin
  if not FileExists(Name) and FileExists(Name + '.old') then
    RenameFile(Name + '.old', Name);
end;

function PrepareToInstall(var NeedsRestart: Boolean): string;
begin
  AppDir := ExpandConstant('{app}');
  WaitForApp;
  MoveAside(AppDir + '\romhop.exe');
  MoveAside(AppDir + '\romhop.com');
  Result := '';
end;

// An old program that still runs cannot be deleted, and still needs _internal (v0.1.4). The new version
// then removes both when it starts.
procedure CurStepChanged(CurStep: TSetupStep);
var
  Old: string;
begin
  if CurStep <> ssPostInstall then
    exit;
  DeleteFile(AppDir + '\romhop.com.old');
  Old := AppDir + '\romhop.exe.old';
  if not FileExists(Old) or DeleteFile(Old) then
    DelTree(AppDir + '\_internal', True, True, True);
end;

procedure DeinitializeSetup;
var
  Code: Integer;
begin
  if AppDir = '' then
    exit;
  // Only after a failed install is the new program missing.
  PutBack(AppDir + '\romhop.exe');
  PutBack(AppDir + '\romhop.com');
  if ExpandConstant('{param:REOPEN|0}') = '1' then
    Exec(AppDir + '\romhop.exe', '', AppDir, SW_SHOWNORMAL, ewNoWait, Code);
end;

// True when Dir is not already a (semicolon-delimited) entry in the user PATH,
// so the [Registry] append runs at most once across reinstalls.
function NeedsAddPath(Dir: string): Boolean;
var
  Path: string;
begin
  if not RegQueryStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', Path) then
    Path := '';
  Result := Pos(';' + Uppercase(Dir) + ';', ';' + Uppercase(Path) + ';') = 0;
end;

function Gone(Name: string): Boolean;
begin
  Name := ExpandConstant('{app}\') + Name;
  Result := DeleteFile(Name) or not FileExists(Name);
end;

// A running program cannot be deleted, and closing its window only hides it in the tray.
procedure StopApp;
var
  Code, Tries: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM romhop.exe /IM romhop.com', '', SW_HIDE, ewWaitUntilTerminated, Code);
  // Windows frees the files some time after the process has ended.
  Tries := 0;
  while not (Gone('romhop.exe') and Gone('romhop.com') and Gone('romhop.exe.old')) and (Tries < 60) do
  begin
    Sleep(250);
    Tries := Tries + 1;
  end;
end;

// Take {app} out of the user PATH and leave every other entry as it is.
procedure RemoveFromPath;
var
  Path, Dir: string;
  P: Integer;
begin
  if not RegQueryStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', Path) then
    exit;
  Dir := ExpandConstant('{app}');
  Path := ';' + Path + ';';
  P := Pos(';' + Uppercase(Dir) + ';', Uppercase(Path));
  if P = 0 then
    exit;
  Delete(Path, P, Length(Dir) + 1);
  RegWriteExpandStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', Copy(Path, 2, Length(Path) - 2));
end;

// Also offers to delete settings and saved data (opt-in; the ROM library is left alone). Mirrors the
// Linux --uninstall prompt.
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep <> usUninstall then
    exit;
  StopApp;
  RemoveFromPath;

  // Config and app data are both in %LOCALAPPDATA%\romhop; %APPDATA%\romhop is from older versions.
  if SuppressibleMsgBox('Also remove RomHop''s settings and local cache?' #13#10 #13#10
            'Will delete:' #13#10
            '  - RomHop settings (settings.ini)' #13#10
            '  - RomHop cache (save-to-game mapping, platform names)' #13#10 #13#10
            'Will NOT touch:' #13#10
            '  - Your downloaded ROM library' #13#10
            '  - Your RetroArch save files and savestates',
            mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES then
  begin
    DelTree(ExpandConstant('{userappdata}\romhop'), True, True, True);
    DelTree(ExpandConstant('{localappdata}\romhop'), True, True, True);
  end;
end;
