; Build only through scripts/build-windows-installer.py: public, hash-bound inputs.
#ifndef NativeVersion
  #error NativeVersion must come from a verified canonical native ZIP
#endif

[Setup]
AppId={{06A61DE5-408C-46E3-8688-98F6C342A80A}
AppName=OrbitChat
AppVersion={#NativeVersion}
AppVerName=OrbitChat {#NativeVersion}
AppPublisher={#PublisherName}
VersionInfoVersion={#NativeVersion}
DefaultDirName={localappdata}\Programs\OrbitChat
DefaultGroupName=OrbitChat
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
MinVersion=10.0
AllowNetworkDrive=no
AllowUNCPath=no
AllowRootDirectory=no
SetupIconFile={#InstallerIcon}
UninstallDisplayIcon={app}\uninstall\OrbitChat.ico
UninstallDisplayName=OrbitChat
UninstallFilesDir={app}\uninstall
UninstallLogMode=overwrite
SignedUninstaller=yes
SignedUninstallerDir={#InstallerCache}
SignTool=orbitchat
OutputDir={#InstallerOutput}
OutputBaseFilename=OrbitChat-Setup-{#NativeVersion}-x86_64
Compression=lzma2/fast
SolidCompression=yes
WizardStyle=modern
; The native helper performs bounded, exact-root process shutdown.
CloseApplications=no
RestartApplications=no
AllowCancelDuringInstall=yes

[Tasks]
Name: "desktopicon"; Description: "Create a Desktop shortcut"; GroupDescription: "Shortcuts:"; Flags: unchecked

[Dirs]
Name: "{app}\runtime"; Flags: uninsneveruninstall

[Files]
#include PayloadEntries

[Icons]
Name: "{group}\OrbitChat"; Filename: "{app}\runtime\orbitchat.exe"; WorkingDir: "{app}\runtime"; IconFilename: "{app}\uninstall\OrbitChat.ico"; AppUserModelID: "OrbitChat.Native"
Name: "{userdesktop}\OrbitChat"; Filename: "{app}\runtime\orbitchat.exe"; WorkingDir: "{app}\runtime"; IconFilename: "{app}\uninstall\OrbitChat.ico"; AppUserModelID: "OrbitChat.Native"; Tasks: desktopicon

[Run]
Filename: "{app}\runtime\orbitchat.exe"; WorkingDir: "{app}\runtime"; Description: "Launch OrbitChat"; Flags: postinstall unchecked skipifsilent nowait

[Code]
const
  InvalidHandle = -1;
  FileAttributeDirectory = $10;
  FileAttributeReparsePoint = $400;
  TrustInstructions = 'Expected publisher subject: {#PublisherMessage}. Certificate thumbprint(s): {#PublisherThumbprints}. For a private release, check the supplied public CER against this identity and install its public certificate in CurrentUser Root and TrustedPublisher. The installer never imports trust.';

type
  TSecurityAttributes = record
    Length: Cardinal;
    Descriptor: Integer;
    Inherit: Integer;
  end;
  TStartupInfo = record
    Size: Cardinal;
    Reserved, Desktop, Title: Integer;
    X, Y, XSize, YSize, XCountChars, YCountChars, FillAttribute, Flags: Cardinal;
    ShowWindow, ReservedLength: Word;
    ReservedBytes, StdInput, StdOutput, StdError: Integer;
  end;
  TProcessInformation = record
    Process, Thread: Integer;
    ProcessId, ThreadId: Cardinal;
  end;
  TBootstrapHandles = array[0..3] of Integer;

function CreateFileW(Name: String; Access, Sharing: Cardinal; Security: Integer;
  Creation, Attributes: Cardinal; Template: Integer): Integer;
  external 'CreateFileW@kernel32.dll stdcall';
function CreateInheritedFile(Name: String; Access, Sharing: Cardinal; var Security: TSecurityAttributes;
  Creation, Attributes: Cardinal; Template: Integer): Integer;
  external 'CreateFileW@kernel32.dll stdcall';
function GetFileAttributesW(Name: String): Cardinal;
  external 'GetFileAttributesW@kernel32.dll stdcall';
function LockFile(Handle: Integer; OffsetLow, OffsetHigh, BytesLow, BytesHigh: Cardinal): Boolean;
  external 'LockFile@kernel32.dll stdcall';
function UnlockFile(Handle: Integer; OffsetLow, OffsetHigh, BytesLow, BytesHigh: Cardinal): Boolean;
  external 'UnlockFile@kernel32.dll stdcall';
function CloseHandle(Handle: Integer): Boolean;
  external 'CloseHandle@kernel32.dll stdcall';
function GetModuleFileNameW(Module: Integer; Filename: String; Size: Cardinal): Cardinal;
  external 'GetModuleFileNameW@kernel32.dll stdcall';
function CreateProcessW(Application, CommandLine: String; ProcessSecurity, ThreadSecurity: Integer;
  InheritHandles: Boolean; CreationFlags: Cardinal; Environment: Integer; Directory: String;
  var Startup: TStartupInfo; var Process: TProcessInformation): Boolean;
  external 'CreateProcessW@kernel32.dll stdcall';
function WaitForSingleObject(Handle: Integer; Milliseconds: Cardinal): Cardinal;
  external 'WaitForSingleObject@kernel32.dll stdcall';
function GetExitCodeProcess(Handle: Integer; var ExitCode: Cardinal): Boolean;
  external 'GetExitCodeProcess@kernel32.dll stdcall';
function TerminateProcess(Handle: Integer; ExitCode: Cardinal): Boolean;
  external 'TerminateProcess@kernel32.dll stdcall';
function MultiByteToWideChar(CodePage, Flags: Cardinal; Input: AnsiString; InputBytes: Integer;
  Output: String; OutputChars: Integer): Integer;
  external 'MultiByteToWideChar@kernel32.dll stdcall';

var
  InstallationLock: Integer;
  RuntimeMoved, RuntimeCommitted, BootstrapReady: Boolean;
  BootstrapNames, BootstrapHashes: array[0..3] of String;
  BootstrapSizes: array[0..3] of Int64;

function RuntimeRoot: String;
begin
  Result := ExpandConstant('{app}\runtime');
end;

function PreviousContainer: String;
begin
  Result := ExpandConstant('{app}\.installer-previous');
end;

function PreviousRuntime: String;
begin
  Result := PreviousContainer + '\runtime';
end;

procedure InitializeState;
begin
  InstallationLock := InvalidHandle;
  BootstrapNames[0] := 'orbitchat-update.exe';
  BootstrapNames[1] := 'msvcp140.dll';
  BootstrapNames[2] := 'vcruntime140.dll';
  BootstrapNames[3] := 'vcruntime140_1.dll';
  BootstrapHashes[0] := '{#BootstrapHash0}';
  BootstrapHashes[1] := '{#BootstrapHash1}';
  BootstrapHashes[2] := '{#BootstrapHash2}';
  BootstrapHashes[3] := '{#BootstrapHash3}';
  BootstrapSizes[0] := {#BootstrapSize0};
  BootstrapSizes[1] := {#BootstrapSize1};
  BootstrapSizes[2] := {#BootstrapSize2};
  BootstrapSizes[3] := {#BootstrapSize3};
end;

function SafeDirectoryTree(Path: String): Boolean;
var
  Attributes: Cardinal;
  Parent: String;
begin
  Result := False;
  if (Length(Path) < 3) or (Path[2] <> ':') or (Path[3] <> '\') then Exit;
  repeat
    Attributes := GetFileAttributesW(Path);
    if Attributes <> $FFFFFFFF then begin
      if ((Attributes and FileAttributeReparsePoint) <> 0) or
         ((Attributes and FileAttributeDirectory) = 0) then Exit;
    end;
    Parent := ExtractFileDir(Path);
    if (Parent = Path) or (Parent = '') then Break;
    Path := Parent;
  until False;
  Result := True;
end;

function AcquireInstallationLock(var Error: String): Boolean;
var
  LockPath: String;
  Attributes: Cardinal;
begin
  Result := False;
  if InstallationLock <> InvalidHandle then begin Result := True; Exit; end;
  if not SafeDirectoryTree(ExpandConstant('{app}')) then begin
    Error := 'Installation ancestors contain a link, reparse point or non-directory.'; Exit;
  end;
  if not ForceDirectories(ExpandConstant('{app}')) then begin
    Error := 'Cannot create the selected installation parent.'; Exit;
  end;
  LockPath := ExpandConstant('{app}\.orbitchat-install.lock');
  Attributes := GetFileAttributesW(LockPath);
  if (Attributes <> $FFFFFFFF) and
     ((Attributes and (FileAttributeReparsePoint or FileAttributeDirectory)) <> 0) then begin
    Error := 'Installation lock is not a regular owned lock file.'; Exit;
  end;
  InstallationLock := CreateFileW(LockPath, $C0000000, 7, 0, 4, $00200080, 0);
  if InstallationLock = InvalidHandle then begin
    Error := 'Cannot open the installation lock.'; Exit;
  end;
  if not LockFile(InstallationLock, 0, 0, $FFFFFFFF, $FFFFFFFF) then begin
    CloseHandle(InstallationLock); InstallationLock := InvalidHandle;
    Error := 'Another OrbitChat updater or installer owns this installation. Wait for it to finish.'; Exit;
  end;
  Result := True;
end;

procedure ReleaseInstallationLock;
begin
  if InstallationLock <> InvalidHandle then begin
    UnlockFile(InstallationLock, 0, 0, $FFFFFFFF, $FFFFFFFF);
    CloseHandle(InstallationLock);
    InstallationLock := InvalidHandle;
  end;
end;

procedure CheckBootstrapFile(Path: String; Index: Integer);
var
  Attributes: Cardinal;
  Bytes: Int64;
begin
  if not SafeDirectoryTree(ExtractFileDir(Path)) then
    RaiseException('Installer bootstrap directory is redirected.');
  Attributes := GetFileAttributesW(Path);
  if (Attributes = $FFFFFFFF) or
     ((Attributes and (FileAttributeReparsePoint or FileAttributeDirectory)) <> 0) or
     (not FileSize64(Path, Bytes)) or (Bytes <> BootstrapSizes[Index]) then
    RaiseException('Installer bootstrap file is missing, redirected or changed: ' + BootstrapNames[Index]);
  if CompareText(GetSHA256OfFile(Path), BootstrapHashes[Index]) <> 0 then
    RaiseException('Installer bootstrap hash validation failed: ' + BootstrapNames[Index]);
end;

procedure PrepareBootstrap(IsUninstall: Boolean);
var
  Index: Integer;
  Source, Destination: String;
begin
  if BootstrapReady then Exit;
  if IsUninstall then begin
    // Check every installed source before copying any byte into the execution directory.
    for Index := 0 to 3 do
      CheckBootstrapFile(ExpandConstant('{app}\uninstall\lifecycle\') + BootstrapNames[Index], Index);
    for Index := 0 to 3 do begin
      Source := ExpandConstant('{app}\uninstall\lifecycle\') + BootstrapNames[Index];
      Destination := ExpandConstant('{tmp}\') + BootstrapNames[Index];
      if not FileCopy(Source, Destination, True) then RaiseException('Cannot copy the verified installer bootstrap.');
    end;
  end else begin
    for Index := 0 to 3 do ExtractTemporaryFile(BootstrapNames[Index]);
  end;
  for Index := 0 to 3 do CheckBootstrapFile(ExpandConstant('{tmp}\') + BootstrapNames[Index], Index);
  BootstrapReady := True;
end;

function ActualSignedCaller: String;
var
  LengthUsed: Cardinal;
begin
  SetLength(Result, 32768);
  LengthUsed := GetModuleFileNameW(0, Result, 32768);
  if (LengthUsed = 0) or (LengthUsed >= 32768) then RaiseException('Cannot identify the actual signed Inno process.');
  SetLength(Result, LengthUsed);
end;

function Utf8Message(Input: AnsiString): String;
var
  Characters: Integer;
begin
  Characters := MultiByteToWideChar(65001, 0, Input, Length(Input), '', 0);
  if Characters <= 0 then begin Result := String(Input); Exit; end;
  SetLength(Result, Characters);
  MultiByteToWideChar(65001, 0, Input, Length(Input), Result, Characters);
end;

function NativeLifecycle(Action, Root: String; var Error: String): Boolean;
var
  Helper, CommandLine, Report: String;
  Security: TSecurityAttributes;
  Startup: TStartupInfo;
  Process: TProcessInformation;
  ReportHandle: Integer;
  ExitCode: Cardinal;
  ReportBytes: Int64;
  Output: AnsiString;
  BootstrapHandles: TBootstrapHandles;
  Index: Integer;
begin
  Result := False;
  for Index := 0 to 3 do BootstrapHandles[Index] := InvalidHandle;
  try
  // Hold READ-only sharing from hash validation through process exit. A late
  // writer cannot replace or modify the helper/CRT files after the hash gate.
  for Index := 0 to 3 do begin
    BootstrapHandles[Index] := CreateFileW(ExpandConstant('{tmp}\') + BootstrapNames[Index],
      $80000000, 1, 0, 3, $00200080, 0);
    if BootstrapHandles[Index] = InvalidHandle then RaiseException('Cannot lock the verified bootstrap executable/DLL.');
    CheckBootstrapFile(ExpandConstant('{tmp}\') + BootstrapNames[Index], Index);
  end;
  Helper := ExpandConstant('{tmp}\orbitchat-update.exe');
  Report := ExpandConstant('{tmp}\native-installer-result.json');
  CheckBootstrapFile(Helper, 0);
  Security.Length := 12; Security.Descriptor := 0; Security.Inherit := 1;
  ReportHandle := CreateInheritedFile(Report, $40000000, 1, Security, 2, $80, 0);
  if ReportHandle = InvalidHandle then begin Error := 'Cannot create native lifecycle result file.'; Exit; end;
  Startup.Reserved := 0; Startup.Desktop := 0; Startup.Title := 0;
  Startup.X := 0; Startup.Y := 0; Startup.XSize := 0; Startup.YSize := 0;
  Startup.XCountChars := 0; Startup.YCountChars := 0; Startup.FillAttribute := 0;
  Startup.ShowWindow := 0; Startup.ReservedLength := 0; Startup.ReservedBytes := 0;
  Startup.Size := 68; Startup.Flags := $100;
  Startup.StdInput := 0; Startup.StdOutput := ReportHandle; Startup.StdError := ReportHandle;
  CommandLine := AddQuotes(Helper) + ' ' + Action + ' ' + AddQuotes(Root) + ' ' + AddQuotes(ActualSignedCaller);
  if not CreateProcessW(Helper, CommandLine, 0, 0, True, $08000000, 0, ExpandConstant('{tmp}'), Startup, Process) then begin
    CloseHandle(ReportHandle); Error := 'Cannot start the verified independent native helper.'; Exit;
  end;
  CloseHandle(Process.Thread);
  try
    if WaitForSingleObject(Process.Process, 180000) <> 0 then begin
      // This handle identifies exactly the temporary helper we created.
      TerminateProcess(Process.Process, 1);
      WaitForSingleObject(Process.Process, 5000);
      Error := 'The independent installer helper exceeded its bounded lifecycle wait.';
    end else if GetExitCodeProcess(Process.Process, ExitCode) then begin
      Result := ExitCode = 0;
      if not Result then Error := 'Native installer validation failed (exit ' + IntToStr(ExitCode) + ').';
    end else Error := 'Cannot read the native installer helper result.';
  finally
    CloseHandle(Process.Process); CloseHandle(ReportHandle);
  end;
  if (not Result) and FileSize64(Report, ReportBytes) and (ReportBytes <= 65536) and LoadStringFromFile(Report, Output) then
    Error := Error + #13#10 + Copy(Utf8Message(Output), 1, 4096);
  if not Result then begin Error := Error + #13#10 + TrustInstructions; Log(Error); end;
  finally
    for Index := 0 to 3 do
      if BootstrapHandles[Index] <> InvalidHandle then CloseHandle(BootstrapHandles[Index]);
  end;
end;

function InitializeSetup: Boolean;
begin
  InitializeState; Result := True;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  // A legacy Electron/NSIS uninstaller may own and remove this whole parent.
  // Reject coexistence before mkdir/lock/native mutations; never uninstall it.
  if FileExists(ExpandConstant('{app}\orbitchat.exe')) then begin
    Result := 'The selected folder contains a legacy OrbitChat installation. Choose a fresh installation folder or handle the legacy installation manually. Its files and user data were preserved.';
    Exit;
  end;
  try
    if not AcquireInstallationLock(Result) then Exit;
    if FileOrDirExists(PreviousContainer) or FileOrDirExists(ExpandConstant('{app}\.installer-failed')) then begin
      Result := 'A retained installer backup or failed runtime exists. Preserve it and resolve the prior incomplete installation before continuing.'; Exit;
    end;
    PrepareBootstrap(False);
    if not NativeLifecycle('installer-preflight', RuntimeRoot, Result) then Exit;
    if DirExists(RuntimeRoot) then begin
      if not ForceDirectories(PreviousContainer) then begin Result := 'Cannot create the owned installer backup parent.'; Exit; end;
      if not RenameFile(RuntimeRoot, PreviousRuntime) then begin
        RemoveDir(PreviousContainer); Result := 'Cannot atomically retain the previous runtime. Existing runtime preserved.'; Exit;
      end;
      RuntimeMoved := True;
    end;
  except
    Result := GetExceptionMessage;
  end;
  if (Result <> '') and (not RuntimeMoved) then ReleaseInstallationLock;
end;

procedure CurStepChanged(Step: TSetupStep);
var
  Error: String;
begin
  if Step = ssPostInstall then begin
    if not NativeLifecycle('installer-preflight', RuntimeRoot, Error) then RaiseException(Error);
    RuntimeCommitted := True;
    if RuntimeMoved then begin
      if NativeLifecycle('installer-clean', PreviousRuntime, Error) then begin
        RuntimeMoved := False;
        RemoveDir(PreviousContainer);
      end else begin
        Error := 'New runtime validated; previous runtime retained because cleanup failed. ' + Error;
        Log(Error);
        SuppressibleMsgBox(Error, mbError, MB_OK, IDOK);
      end;
    end;
  end;
end;

procedure RestorePreviousRuntime;
var
  FailedContainer: String;
begin
  if RuntimeMoved and (not RuntimeCommitted) then begin
    if FileOrDirExists(RuntimeRoot) then begin
      FailedContainer := ExpandConstant('{app}\.installer-failed');
      if FileOrDirExists(FailedContainer) or (not ForceDirectories(FailedContainer)) or
         (not RenameFile(RuntimeRoot, FailedContainer + '\runtime')) then begin
        Log('CRITICAL: failed new runtime could not be retained; original remains at ' + PreviousRuntime); Exit;
      end;
    end;
    if not RenameFile(PreviousRuntime, RuntimeRoot) then begin
      Log('CRITICAL: previous runtime restore failed; original remains at ' + PreviousRuntime); Exit;
    end;
    RemoveDir(PreviousContainer);
    RuntimeMoved := False;
    Log('Restored the complete previous runtime after incomplete installation.');
  end;
end;

procedure DeinitializeSetup;
begin
  try RestorePreviousRuntime; finally ReleaseInstallationLock; end;
end;

function InitializeUninstall: Boolean;
begin
  // Inno calls this before its interactive confirmation. Do not stop the app,
  // create namespaces or remove files when the user can still cancel.
  InitializeState; Result := True;
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Error: String;
begin
  if Step = usUninstall then begin
    // Inno 6.2.2 invokes this after confirmation and propagates exceptions
    // before PerformUninstall, preserving its registration and owned files.
    if not AcquireInstallationLock(Error) then RaiseException(Error);
    PrepareBootstrap(True);
    // Cleanup reads CURRENT marker, including updater N+1 file names.
    if not NativeLifecycle('installer-clean', RuntimeRoot, Error) then RaiseException(Error);
  end;
end;

procedure DeinitializeUninstall;
begin
  ReleaseInstallationLock;
end;
