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

[UninstallDelete]
Type: files; Name: "{app}\*.old"

[Icons]
Name: "{autoprograms}\Highwater"; Filename: "{app}\highwater.exe"
Name: "{autodesktop}\Highwater"; Filename: "{app}\highwater.exe"; Tasks: desktop

[Run]
Filename: "{app}\highwater.exe"; Description: "Open Highwater"; Flags: nowait postinstall skipifsilent
; An update started from inside Highwater shows no last page to tick, so it asks with /REOPEN=1.
Filename: "{app}\highwater.exe"; Flags: nowait skipifnotsilent; Check: Reopening; BeforeInstall: PutBackBeforeOpening

[Code]
const
  EnvKey = 'Environment';
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';

var
  { Where each program moved aside was, and where it is now, in the same order. }
  MovedFrom, MovedTo: TArrayOfString;
  AskedToQuit, Finished: Boolean;

{ True when Highwater started this setup and expects to be opened again. }
function Reopening: Boolean;
begin
  Result := ExpandConstant('{param:REOPEN|0}') = '1';
end;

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
  its place, and the old file is deleted once setup is done, or by the next update if it's still
  running then. Until setup is done it's the way back, so nothing may delete it earlier. }
function MoveAside(Name: String): String;
var
  Path, Old: String;
  I, Count: Integer;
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
  if RenameFile(Path, Old) then
  begin
    Count := GetArrayLength(MovedFrom);
    SetArrayLength(MovedFrom, Count + 1);
    SetArrayLength(MovedTo, Count + 1);
    MovedFrom[Count] := Path;
    MovedTo[Count] := Old;
  end
  else
    Result := Name + ' is in use and can''t be replaced. Close it, then try again.';
end;

{ Undoes MoveAside, for a setup that didn't finish. }
procedure PutBack;
var
  I: Integer;
begin
  for I := 0 to GetArrayLength(MovedFrom) - 1 do
    if FileExists(MovedTo[I]) then
    begin
      { A new program that was only partly copied, or never used. }
      DeleteFile(MovedFrom[I]);
      if RenameFile(MovedTo[I], MovedFrom[I]) then
        Log('Put back ' + MovedFrom[I])
      else
        Log('Could not put back ' + MovedFrom[I] + ' from ' + MovedTo[I]);
    end;
end;

{ When a program can't be copied, setup offers to skip it and still finishes. That program has no
  new file, so the old one goes back. False if one couldn't. }
function PutBackSkipped: Boolean;
var
  I: Integer;
begin
  Result := True;
  for I := 0 to GetArrayLength(MovedFrom) - 1 do
    if FileExists(MovedTo[I]) and not FileExists(MovedFrom[I]) then
    begin
      if RenameFile(MovedTo[I], MovedFrom[I]) then
        Log('Put back ' + MovedFrom[I])
      else
      begin
        Log('Could not put back ' + MovedFrom[I] + ' from ' + MovedTo[I]);
        Result := False;
      end;
    end;
end;

{ [Run] comes before ssPostInstall, so a program that was skipped has to be back by now. }
procedure PutBackBeforeOpening;
begin
  PutBackSkipped;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  { Asks a running Highwater to save and quit, wherever it was started from. }
  ExtractTemporaryFile('highwater.exe');
  if Exec(ExpandConstant('{tmp}\highwater.exe'), '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code) then
    AskedToQuit := True;
  Result := MoveAside('highwater.exe');
  if Result = '' then Result := MoveAside('tide.exe');
end;

procedure CurStepChanged(Step: TSetupStep);
begin
  if Step = ssPostInstall then
  begin
    Finished := True;
    { Programs moved aside, now or by an earlier update. One that's still running stays. }
    if PutBackSkipped then DelTree(ExpandConstant('{app}\*.old'), False, True, False);
    SetOnPath(WizardIsTaskSelected('path'));
  end;
end;

{ Runs however setup ends. }
procedure DeinitializeSetup;
var
  App: String;
  Code: Integer;
begin
  if Finished then Exit;
  PutBack;
  if not (AskedToQuit and Reopening) then Exit;
  App := ExpandConstant('{app}\highwater.exe');
  if not FileExists(App) then Exit;
  Log('Opening the old ' + App);
  Exec(App, '', '', SW_SHOWNORMAL, ewNoWait, Code);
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
