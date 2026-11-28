; SpeakThat + ADHD Bionic Reader v0.2.1 — User-Level Inno Setup Installer
; Requires zero administrator privileges (Installs into %LOCALAPPDATA%\Programs\SpeakThat)

[Setup]
AppId={{8E9A5C2B-4F1D-4A3E-9B7C-1D2E3F4A5B6C}
AppName=SpeakThat
AppVersion=0.2.1
AppVerName=SpeakThat + ADHD Bionic Reader v0.2.1
AppPublisher=Abdullah Mohammad Zakaria
AppPublisherURL=https://github.com/amzmihon/Speak-That-Windows
AppSupportURL=https://github.com/amzmihon/Speak-That-Windows/issues
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\SpeakThat
DefaultGroupName=SpeakThat
DisableProgramGroupPage=yes
OutputDir=..\dist
OutputBaseFilename=SpeakThat-Setup-v0.2.1
SetupIconFile=..\brand\production\favicon.ico
UninstallDisplayIcon={app}\speakthat.exe
AppMutex=Local\SpeakThat_SingleInstance_Mutex
CloseApplications=force
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "autostart"; Description: "Start SpeakThat automatically with Windows (System Tray)"; GroupDescription: "Startup:"

[Files]
Source: "..\dist\SpeakThat-v0.2.1-win64\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\SpeakThat"; Filename: "{app}\speakthat.exe"; WorkingDir: "{app}"
Name: "{group}\Uninstall SpeakThat"; Filename: "{uninstallexe}"
Name: "{userdesktop}\SpeakThat"; Filename: "{app}\speakthat.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "SpeakThat"; ValueData: """{app}\speakthat.exe"" --minimized"; Flags: uninsdeletevalue; Tasks: autostart
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "SpeakThat"; Flags: uninsdeletevalue

[Run]
Filename: "{app}\speakthat.exe"; Description: "{cm:LaunchProgram,SpeakThat}"; Flags: nowait postinstall skipifsilent

[Code]
const
  WM_TRAY_SHUTDOWN = $8000 + 103;

function PostMessage(hWnd: HWND; Msg: UINT; wParam: Longint; lParam: Longint): BOOL;
  external 'PostMessageW@user32.dll stdcall';

procedure CloseRunningSpeakThat;
var
  TrayWnd: HWND;
  Retries: Integer;
begin
  if CheckForMutexes('Local\SpeakThat_SingleInstance_Mutex') then
  begin
    TrayWnd := FindWindowByWindowName('SpeakThatTrayWindow');
    if TrayWnd <> 0 then
    begin
      PostMessage(TrayWnd, WM_TRAY_SHUTDOWN, 0, 0);
      Retries := 0;
      while CheckForMutexes('Local\SpeakThat_SingleInstance_Mutex') and (Retries < 25) do
      begin
        Sleep(100);
        Retries := Retries + 1;
      end;
    end;
  end;
end;

function InitializeSetup(): Boolean;
begin
  CloseRunningSpeakThat;
  Result := True;
end;

function InitializeUninstall(): Boolean;
begin
  CloseRunningSpeakThat;
  Result := True;
end;
