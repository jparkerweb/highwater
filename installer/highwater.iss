; The Windows installer. Build it with scripts/windows-installer.sh.
; It installs for the current user only, so Windows asks for no administrator password.

#ifndef Version
  #error Pass the version, as in /DVersion=1.2.3
#endif

[Setup]
; Never change AppId: it's how Windows knows a new version replaces the old one.
AppId={{6E0B6C53-52E8-4E0C-9F0B-5C1B7D0A4F27}
AppName=Highwater
AppVersion={#Version}
AppVerName=Highwater {#Version}
AppPublisher=Justin Parker
AppPublisherURL=https://highwater.equilllabs.com
AppSupportURL=https://github.com/jparkerweb/highwater/issues
AppUpdatesURL=https://github.com/jparkerweb/highwater/releases/latest
VersionInfoVersion={#Version}
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DefaultDirName={autopf}\Highwater
DisableProgramGroupPage=yes
DisableDirPage=auto
SourceDir=..
OutputDir={#OutDir}
OutputBaseFilename=highwater-v{#Version}-windows-x64-setup
SetupIconFile=assets\icon.ico
WizardSmallImageFile=assets\icon.png
WizardStyle=modern dynamic
UninstallDisplayIcon={app}\highwater.exe
UninstallDisplayName=Highwater
Compression=lzma2/max
SolidCompression=yes
ChangesEnvironment=yes
; Highwater is asked to quit below, and a program still running is moved aside rather than
; closed, so an agent's "tide mcp" keeps going. Windows' own way of closing programs would also
; close the terminal a running tide is in.
CloseApplications=no

[Tasks]
Name: path; Description: "Let me use the tide command in any terminal"
Name: desktop; Description: "Add a desktop shortcut"; Flags: unchecked

[Files]
Source: "{#BinDir}\highwater.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BinDir}\tide.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "assets\fonts\LICENSES.md"; DestDir: "{app}"; DestName: "FONT-LICENSES.md"; Flags: ignoreversion

[InstallDelete]
; Moved aside by an earlier update, and no longer running.
Type: files; Name: "{app}\*.old"

[UninstallDelete]
Type: files; Name: "{app}\*.old"

[Icons]
Name: "{autoprograms}\Highwater"; Filename: "{app}\highwater.exe"
Name: "{autodesktop}\Highwater"; Filename: "{app}\highwater.exe"; Tasks: desktop

[Run]
Filename: "{app}\highwater.exe"; Description: "Open Highwater"; Flags: nowait postinstall skipifsilent

[Code]
const
  EnvKey = 'Environment';
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';

{ The user's PATH without our folder. Everything else keeps its order and spelling. }
function PathWithout(Path, Dir: String): String;
var
  Part: String;
  At: Integer;
begin
  Result := '';
  while Path <> '' do
  begin
    At := Pos(';', Path);
    if At = 0 then At := Length(Path) + 1;
    Part := Copy(Path, 1, At - 1);
    Delete(Path, 1, At);
    if (Part <> '') and (CompareText(RemoveBackslashUnlessRoot(Part), Dir) <> 0) then
    begin
      if Result <> '' then Result := Result + ';';
      Result := Result + Part;
    end;
  end;
end;

procedure SetOnPath(Wanted: Boolean);
var
  Old, New, Dir: String;
begin
  Dir := ExpandConstant('{app}');
  if not RegQueryStringValue(HKCU, EnvKey, 'Path', Old) then
  begin
    { A PATH that's there but can't be read must not be replaced. }
    if RegValueExists(HKCU, EnvKey, 'Path') then Exit;
    Old := '';
  end;
  if Wanted = (Pos(';' + Uppercase(Dir) + ';', ';' + Uppercase(Old) + ';') > 0) then Exit;
  New := PathWithout(Old, Dir);
  if Wanted then
  begin
    if New <> '' then New := New + ';';
    New := New + Dir;
  end;
  if New <> Old then RegWriteExpandStringValue(HKCU, EnvKey, 'Path', New);
end;

{ A program that's still running can't be replaced, but it can be renamed. The new one goes in
  its place, and the old file is deleted by the next update. }
function MoveAside(Name: String): String;
var
  Path, Old: String;
  I: Integer;
begin
  Result := '';
  Path := ExpandConstant('{app}\') + Name;
  if not FileExists(Path) then Exit;
  Old := Path + '.old';
  I := 1;
  while FileExists(Old) and not DeleteFile(Old) do
  begin
    Old := Path + '.' + IntToStr(I) + '.old';
    I := I + 1;
  end;
  if not RenameFile(Path, Old) then
    Result := Name + ' is in use and can''t be replaced. Close it, then try again.';
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  { Asks a running Highwater to save and quit, wherever it was started from. }
  ExtractTemporaryFile('highwater.exe');
  Exec(ExpandConstant('{tmp}\highwater.exe'), '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Result := MoveAside('highwater.exe');
  if Result = '' then Result := MoveAside('tide.exe');
end;

procedure CurStepChanged(Step: TSetupStep);
begin
  if Step = ssPostInstall then SetOnPath(WizardIsTaskSelected('path'));
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Code: Integer;
  Startup, Data: String;
begin
  if Step = usUninstall then
  begin
    Exec(ExpandConstant('{app}\highwater.exe'), '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
    SetOnPath(False);
    { "Start with the computer" is set by the app. Only remove it if it starts this copy. }
    if RegQueryStringValue(HKCU, RunKey, 'Highwater', Startup) and
       (Pos(Uppercase(ExpandConstant('{app}\')), Uppercase(Startup)) > 0) then
      RegDeleteValue(HKCU, RunKey, 'Highwater');
  end;
  if (Step = usPostUninstall) and not UninstallSilent then
  begin
    Data := ExpandConstant('{userappdata}\Highwater');
    if DirExists(Data) and
       (MsgBox('Also delete your Highwater settings, history and themes?' + #13#10#13#10 +
               'Choose No to keep them for next time.', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES) then
      DelTree(Data, True, True, True);
  end;
end;
