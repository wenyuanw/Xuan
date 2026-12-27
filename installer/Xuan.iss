; A per-user, offline installer. The viewer's preferences and album databases
; are stored separately by the application and are never installer payloads.
#define Viewer "..\dist\Xuan.exe"
#define XuanVersion GetStringFileInfo(Viewer, "ProductVersion")
#define Project "https://github.com/wenyuanw/Xuan"

[Setup]
#ifdef XuanSetupTest
; Only the integration test compiles this variant. Keep it independent of the
; user's installation, shortcuts and settings, including on repeated runs.
AppId=Xuan-Test-{#XuanSetupTest}
DefaultDirName={src}\Program
UninstallDisplayName=Xuan Setup Test {#XuanSetupTest}
VersionInfoDescription=Xuan Test {#XuanSetupTest}
#define Programs "{src}\Test Start Menu"
#define Desktop "{src}\Test Desktop"
#else
AppId={{B8846B03-53D1-4276-B9F2-38A25AC3C9BE}
DefaultDirName={userpf}\Xuan
UninstallDisplayName=Xuan
VersionInfoDescription=Xuan 安装程序
#define Programs "{userprograms}"
#define Desktop "{userdesktop}"
#endif
AppName=Xuan
AppVersion={#XuanVersion}
AppVerName=Xuan {#XuanVersion}
AppPublisher=wenyuanw
AppPublisherURL={#Project}
AppSupportURL={#Project}/issues
AppUpdatesURL={#Project}
VersionInfoVersion={#XuanVersion}.0
VersionInfoProductName=Xuan
VersionInfoProductVersion={#XuanVersion}.0
VersionInfoCompany=wenyuanw
UninstallDisplayIcon={app}\Xuan.exe
SetupIconFile=..\assets\xuan-a5.ico
PrivilegesRequired=lowest
ArchitecturesInstallIn64BitMode=x64compatible
ArchitecturesAllowed=x64compatible
MinVersion=10.0.22000
DisableWelcomePage=yes
DisableDirPage=no
DisableProgramGroupPage=yes
DisableReadyPage=yes
ShowLanguageDialog=no
UsePreviousTasks=yes
UsePreviousAppDir=yes
AllowNetworkDrive=no
AllowUNCPath=no
CloseApplications=yes
CloseApplicationsFilter=Xuan.exe
RestartApplications=no
WizardStyle=modern dynamic windows11 hidebevels
WizardSmallImageFile=..\target\installer\xuan.png
WizardImageFile=..\target\installer\xuan.png
Compression=lzma2/max
SolidCompression=yes
OutputDir=..\dist
OutputBaseFilename=Xuan-Setup-{#XuanVersion}-x64
SetupLogging=no

[Languages]
Name: "zhcn"; MessagesFile: "compiler:Default.isl"

#include "zh-CN.iss"

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式"; Flags: unchecked

[Files]
Source: "{#Viewer}"; DestDir: "{app}"; Flags: replacesameversion
Source: "..\dist\QuickStart.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\Xuan.LibRaw.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\Xuan.LibRaw.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{#Programs}\Xuan"; Filename: "{app}\Xuan.exe"; WorkingDir: "{app}"
Name: "{#Desktop}\Xuan"; Filename: "{app}\Xuan.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\Xuan.exe"; WorkingDir: "{app}"; Description: "打开 Xuan"; Flags: nowait postinstall skipifsilent; Check: CanLaunchViewer

[Code]
var
  DesktopChoice: TNewCheckBox;

function CanLaunchViewer: Boolean;
begin
  { A portable copy may still be used for culling. Never launch a second
    copy on top of the active album from the setup completion page. }
  Result := FindWindowByClassName('Xuan.NativePhotoBrowser') = 0;
end;

procedure InitializeWizard;
begin
  { Reuse the installed location. A second directory with the same AppId
    would leave the old program behind with no registered uninstaller. }
  if GetPreviousData('XuanDirectory', '') <> '' then begin
    WizardForm.DirEdit.ReadOnly := True;
    WizardForm.DirBrowseButton.Enabled := False;
    WizardForm.SelectDirBrowseLabel.Caption := '将在原位置更新。照片、星标和待删记录会保留。';
  end;

  { Keep the install folder and the one optional task on the same page. }
  DesktopChoice := TNewCheckBox.Create(WizardForm);
  DesktopChoice.Parent := WizardForm.SelectDirPage;
  DesktopChoice.Caption := '创建桌面快捷方式';
  DesktopChoice.Left := WizardForm.DirEdit.Left;
  DesktopChoice.Top := WizardForm.DirEdit.Top + WizardForm.DirEdit.Height + ScaleY(16);
  DesktopChoice.Width := WizardForm.DirEdit.Width;
  DesktopChoice.Height := ScaleY(22);
  DesktopChoice.Checked := WizardIsTaskSelected('desktopicon');

  { Preserve the square A5 mark on the otherwise portrait finish panel. }
  with WizardForm.WizardBitmapImage2 do begin
    Width := ScaleX(88);
    Height := Width;
    Left := (WizardForm.FinishedHeadingLabel.Left - Width) div 2;
    Top := WizardForm.FinishedHeadingLabel.Top;
  end;
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := PageID = wpSelectTasks;
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpSelectDir then
    WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
end;

function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if (CurPageID = wpSelectDir) and not WizardSilent then begin
    if DesktopChoice.Checked then
      WizardSelectTasks('desktopicon')
    else
      WizardSelectTasks('!desktopicon');
  end;
end;

procedure RegisterPreviousData(PreviousDataKey: Integer);
begin
  SetPreviousData(PreviousDataKey, 'XuanDirectory', WizardDirValue);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Target, Previous: String;
  Installed, Available: Int64;
begin
  Result := '';
  Target := AddBackslash(WizardDirValue);
  Previous := GetPreviousData('XuanDirectory', '');
  { Do not claim existing portable copies or an unrelated quick-start file.
    Otherwise a later uninstall could delete files we did not install. }
  if Previous = '' then begin
    if FileExists(Target + 'Xuan.exe') or FileExists(Target + 'QuickStart.txt') or
       FileExists(Target + 'Xuan.LibRaw.dll') or FileExists(Target + 'Xuan.LibRaw.txt') then
      Result := '此文件夹已包含 Xuan 同名文件。请选择其他文件夹，以保留原来的文件。';
  end else if CompareText(Target, AddBackslash(Previous)) <> 0 then
    Result := '请在原位置更新 Xuan。如需更换目录，请先卸载已安装的版本。'
  else if GetPackedVersion(Target + 'Xuan.exe', Installed) and
          StrToVersion('{#XuanVersion}', Available) and
          (ComparePackedVersion(Installed, Available) > 0) then
    Result := '已安装更新版本的 Xuan，请使用相同或更新版本的安装包。';
end;
