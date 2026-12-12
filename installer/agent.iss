; Agent installer. Build with `python voice/package_windows.py --installer`, which stages the files
; and passes AppVersion, Root, StageDir and OutputDir (and WithVoices) to ISCC.
#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

[Setup]
AppId={{8F3C2A61-6B1E-4D8F-9A57-3E2B7C41D9A0}
AppName=Agent
AppVersion={#AppVersion}
AppVerName=Agent {#AppVersion}
; Per-user and writable, so Agent can keep its data beside the app and update itself without admin.
DefaultDirName={localappdata}\Programs\Agent
PrivilegesRequired=lowest
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#OutputDir}
OutputBaseFilename=Agent-Setup-{#AppVersion}
SetupIconFile={#Root}\assets\brand\agent.ico
UninstallDisplayIcon={app}\target\release\agent.exe
UninstallDisplayName=Agent
WizardStyle=modern dark
WizardImageFile={#Root}\assets\brand\installer-wide.png,{#Root}\assets\brand\installer-wide@2x.png
WizardSmallImageFile={#Root}\assets\brand\installer-small.png,{#Root}\assets\brand\installer-small@2x.png
Compression=lzma2/max
SolidCompression=yes
CloseApplications=yes
; Python environments (about 5 GB) and voice models downloaded by Setup.cmd.
ExtraDiskSpaceRequired=9000000000

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "{#StageDir}\app\*"; DestDir: "{app}"; Flags: recursesubdirs createallsubdirs ignoreversion
#ifdef WithVoices
; Keep clips a user replaced when reinstalling.
Source: "{#StageDir}\voices\*"; DestDir: "{app}"; Flags: recursesubdirs createallsubdirs onlyifdoesntexist
#endif

[Icons]
Name: "{autoprograms}\Agent"; Filename: "{app}\target\release\agent.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\Agent"; Filename: "{app}\target\release\agent.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\target\release\agent.exe"; WorkingDir: "{app}"; Description: "Launch Agent"; Flags: postinstall nowait skipifsilent

[UninstallDelete]
; Python environments, settings, update leftovers and replaced files. The shared Hugging Face
; model cache in the user profile is left for other apps.
Type: filesandordirs; Name: "{app}\local"
Type: filesandordirs; Name: "{app}\target"
Type: filesandordirs; Name: "{app}\voice"
Type: files; Name: "{app}\*.old"

[Code]
function InitializeSetup(): Boolean;
begin
  Result := True;
  if not FileExists(ExpandConstant('{sys}\nvidia-smi.exe')) then
    Result := SuppressibleMsgBox('Agent''s local voice engine needs an NVIDIA GPU and driver, ' +
      'and none was found.' + #13#10#13#10 + 'Install anyway?', mbConfirmation, MB_YESNO, IDYES) = IDYES;
end;

{ Installs the Python environments and downloads the voice models in a visible console. }
procedure CurStepChanged(CurStep: TSetupStep);
var
  Code: Integer;
begin
  if CurStep <> ssPostInstall then
    exit;
  WizardForm.StatusLabel.Caption :=
    'Setting up the local voice engine. This downloads several GB and can take 10-30 minutes...';
  if not Exec(ExpandConstant('{cmd}'), '/c ""' + ExpandConstant('{app}\Setup.cmd') + '" --installed"',
    ExpandConstant('{app}'), SW_SHOW, ewWaitUntilTerminated, Code) or (Code <> 0) then
    SuppressibleMsgBox('Agent was installed, but the voice engine setup did not finish.' + #13#10#13#10 +
      'Check your internet connection, then run Setup.cmd in' + #13#10 + ExpandConstant('{app}') + #13#10 +
      'to retry. Studio works without it.', mbError, MB_OK, IDOK);
end;

{ Python packages nest deeply; rd with a \\?\ path also removes files beyond MAX_PATH. }
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Code: Integer;
begin
  if CurUninstallStep <> usPostUninstall then
    exit;
  if DirExists(ExpandConstant('{app}\local')) then
    Exec(ExpandConstant('{cmd}'), '/c rd /s /q "\\?\' + ExpandConstant('{app}\local') + '"', '',
      SW_HIDE, ewWaitUntilTerminated, Code);
  RemoveDir(ExpandConstant('{app}'));
end;
