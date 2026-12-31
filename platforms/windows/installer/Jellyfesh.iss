; The Windows installer of Jellyfesh, Jellyfesh-<version>-Windows-Setup.exe (docs/windows.md,
; docs/install.md, ADR-0042):
;
;   * one Setup for x64 and Arm64 PCs, which installs the build made for the PC's own processor;
;   * for the current user (the default, without administrator rights, in
;     %LOCALAPPDATA%\Programs\Jellyfesh) or, as the person chooses at Setup's start, for all users
;     (in C:\Program Files\Jellyfesh, with an administrator's permission);
;   * the guide (installer/guide/<language>.txt, written by tools/release/install_guide.py) before
;     the folder is chosen: what Jellyfesh is, where it installs, what is free, what Jellyfesh Pro
;     adds and how it is unlocked, privacy in short, and links to the legal texts on the website
;     (links only: they are drafts until final, so there is no licence to accept);
;   * the folder chosen on Select Destination Location, which only a new, empty or earlier
;     Jellyfesh folder may be, as an update empties it first; the Ready to Install page shows it;
;   * a Start menu shortcut, and an uninstaller listed in Settings > Apps, in a folder of its own
;     beside the app's (docs/windows.md, "The app's folder"): Jellyfesh.exe, App, Licences, Plugins
;     and Uninstall are all that is in Jellyfesh's folder;
;   * over any earlier version, in the folder it is in: the folder's old files are removed first;
;     the settings, library and caches live elsewhere (%APPDATA%\Jellyfesh,
;     %LOCALAPPDATA%\Jellyfesh) and are kept, also when Jellyfesh is uninstalled.
;
; scripts/installer.ps1 compiles it with Inno Setup 6.3 or later from the folders that
; scripts/build.ps1 publishes, split into what is the same for both processors and what is not:
;
;   ISCC /DJfVersion=0.0.7 /DJfFileVersion=0.0.7.0 /DJfBoth=<publish\setup\both>
;        /DJfX64=<publish\setup\x64> /DJfArm64=<publish\setup\arm64> /O<folder> /F<file name> Jellyfesh.iss
;
; with /DJfSign /Sjellyfesh=<signtool command ending in $f> to sign Setup and the uninstaller.

#if VER < EncodeVer(6, 3, 0)
  #error Inno Setup 6.3 or later is needed (the x64compatible and arm64 architectures)
#endif
#ifndef JfVersion
  #error Pass /DJfVersion, /DJfFileVersion, /DJfBoth, /DJfX64 and /DJfArm64 (scripts/installer.ps1 does)
#endif

; Chinese has been an official translation since Inno Setup 7.0; with an older compiler Setup is in
; English and Japanese only.
#define JfChineseSimplified FileExists(AddBackslash(CompilerPath) + "Languages\ChineseSimplified.isl")
#define JfChineseTraditional FileExists(AddBackslash(CompilerPath) + "Languages\ChineseTraditional.isl")

[Setup]
; Windows and every later installer recognise Jellyfesh by this id: never change it.
AppId={{9AC75CB1-82E8-4F40-B9EB-72E1AB627A4E}
AppName=Jellyfesh
AppVersion={#JfVersion}
AppPublisher=The Jellyfesh authors
#ifdef JfWebsite
AppPublisherURL={#JfWebsite}
AppSupportURL={#JfWebsite}
#endif
VersionInfoVersion={#JfFileVersion}
VersionInfoProductName=Jellyfesh
VersionInfoDescription=Jellyfesh Setup
; Per user by default, never asking for administrator rights; Setup's first dialog (or /ALLUSERS,
; /CURRENTUSER) may install for all users instead. An update keeps the way the earlier version was
; installed (UsePreviousPrivileges, the default).
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
; {autopf} is %LOCALAPPDATA%\Programs per user, C:\Program Files for all users.
DefaultDirName={autopf}\Jellyfesh
; The person chooses the folder, at an update too: the page suggests the one Jellyfesh is in
; (UsePreviousAppDir, the default), and another folder moves Jellyfesh there (CurStepChanged below
; removes the earlier one). The Ready to Install page always shows it.
DisableDirPage=no
AlwaysShowDirOnReadyPage=yes
DisableProgramGroupPage=yes
; 64-bit Windows 10 version 1809 or later, on x64 or Arm64 processors.
ArchitecturesAllowed=x64compatible or arm64
ArchitecturesInstallIn64BitMode=x64compatible or arm64
MinVersion=10.0.17763
WizardStyle=modern
ShowLanguageDialog=auto
SetupIconFile=..\src\Jellyfesh.App\Assets\Icons\ice.ico
UninstallDisplayIcon={app}\Jellyfesh.exe
UninstallDisplayName=Jellyfesh
; Not beside Jellyfesh.exe, as until v0.1.2. [InstallDelete] removes the earlier uninstaller with the rest,
; at every update, and this Setup writes one for all it installs.
UninstallFilesDir={app}\Uninstall
; A running Jellyfesh is closed (after asking) before its files are replaced.
CloseApplications=yes
RestartApplications=no
OutputDir=..\artifacts
OutputBaseFilename=Jellyfesh-{#JfVersion}-Windows-Setup
Compression=lzma2/max
SolidCompression=yes
#ifdef JfSign
SignTool=jellyfesh
SignedUninstaller=yes
#endif

[Languages]
; Each with the guide in its language, shown before the folder is chosen.
Name: "english"; MessagesFile: "compiler:Default.isl"; InfoBeforeFile: "guide\en.txt"
#if JfChineseSimplified
Name: "chinesesimplified"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"; InfoBeforeFile: "guide\zh-Hans.txt"
#endif
#if JfChineseTraditional
Name: "chinesetraditional"; MessagesFile: "compiler:Languages\ChineseTraditional.isl"; InfoBeforeFile: "guide\zh-Hant.txt"
#endif
Name: "japanese"; MessagesFile: "compiler:Languages\Japanese.isl"; InfoBeforeFile: "guide\ja.txt"

[CustomMessages]
english.JfReadyFor=Installed for:
english.JfForYou=you only
english.JfForAll=all users of this PC
english.JfReadyData=Your settings, library and sign-ins stay apart from the app, in %APPDATA%\Jellyfesh and %LOCALAPPDATA%\Jellyfesh, also after an uninstall.
english.JfFolderInUse=This folder already holds other files. Choose a new or empty folder for Jellyfesh: an update replaces everything in its folder.
japanese.JfReadyFor=インストール対象：
japanese.JfForYou=自分だけ
japanese.JfForAll=この PC のすべてのユーザー
japanese.JfReadyData=設定、ライブラリ、サインイン情報はアプリとは別に %APPDATA%\Jellyfesh と %LOCALAPPDATA%\Jellyfesh に保存され、アンインストールしても残ります。
japanese.JfFolderInUse=このフォルダにはすでにほかのファイルがあります。Jellyfesh には新しいフォルダか空のフォルダを選んでください。アップデートではフォルダの中身がすべて置き換わります。
#if JfChineseSimplified
chinesesimplified.JfReadyFor=安装对象：
chinesesimplified.JfForYou=只为你
chinesesimplified.JfForAll=这台电脑的所有用户
chinesesimplified.JfReadyData=你的设置、资料库和登录信息与应用分开保存在 %APPDATA%\Jellyfesh 和 %LOCALAPPDATA%\Jellyfesh 中，卸载后仍会保留。
chinesesimplified.JfFolderInUse=此文件夹中已有其他文件。请为 Jellyfesh 选择新的或空的文件夹：更新会替换其文件夹中的所有内容。
#endif
#if JfChineseTraditional
chinesetraditional.JfReadyFor=安裝對象：
chinesetraditional.JfForYou=只為你
chinesetraditional.JfForAll=這台電腦的所有使用者
chinesetraditional.JfReadyData=你的設定、資料庫和登入資訊與應用程式分開儲存在 %APPDATA%\Jellyfesh 和 %LOCALAPPDATA%\Jellyfesh 中，解除安裝後仍會保留。
chinesetraditional.JfFolderInUse=此資料夾中已有其他檔案。請為 Jellyfesh 選擇新的或空的資料夾：更新會取代其資料夾中的所有內容。
#endif

[InstallDelete]
; An update empties the folder first, so nothing an older version had and this one has not stays
; behind. Only a Jellyfesh folder (one with Jellyfesh.exe): Setup accepts no other folder that holds
; files (NextButtonClick and PrepareToInstall below), and this checks again.
Type: filesandordirs; Name: "{app}\*"; Check: IsJellyfeshFolder(ExpandConstant('{app}'))

[UninstallDelete]
; An uninstall removes the folders its Setup made. After an update in place Jellyfesh's folder was there
; before, and would stay behind empty.
Type: dirifempty; Name: "{app}"

[Files]
; What is the same for both processors is in Setup once. Each processor's own files are compressed apart
; (solidbreak), so that Setup need not read through the other's.
Source: "{#JfBoth}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#JfX64}\*"; DestDir: "{app}"; Check: not IsArm64; Flags: ignoreversion recursesubdirs createallsubdirs solidbreak
Source: "{#JfArm64}\*"; DestDir: "{app}"; Check: IsArm64; Flags: ignoreversion recursesubdirs createallsubdirs solidbreak

[Icons]
Name: "{autoprograms}\Jellyfesh"; Filename: "{app}\Jellyfesh.exe"; WorkingDir: "{app}"

[Run]
; As the person who started Setup, also after an install for all users (postinstall's default).
Filename: "{app}\Jellyfesh.exe"; Description: "{cm:LaunchProgram,Jellyfesh}"; Flags: nowait postinstall skipifsilent

[Code]
// Whether Dir holds Jellyfesh: an earlier version installed there.
function IsJellyfeshFolder(const Dir: String): Boolean;
begin
  Result := FileExists(AddBackslash(Dir) + 'Jellyfesh.exe');
end;

// Whether Dir is missing or holds nothing.
function IsEmptyOrMissing(const Dir: String): Boolean;
var
  FindRec: TFindRec;
begin
  Result := True;
  if not DirExists(Dir) then
    Exit;
  if FindFirst(AddBackslash(Dir) + '*', FindRec) then
  begin
    try
      repeat
        if (FindRec.Name <> '.') and (FindRec.Name <> '..') then
        begin
          Result := False;
          Break;
        end;
      until not FindNext(FindRec);
    finally
      FindClose(FindRec);
    end;
  end;
end;

// Whether Jellyfesh may install into Dir: a new, empty or earlier Jellyfesh folder only, as an
// update replaces everything in it.
function IsUsableFolder(const Dir: String): Boolean;
begin
  Result := IsEmptyOrMissing(Dir) or IsJellyfeshFolder(Dir);
end;

// Select Destination Location (and /DIR= in a silent install, which then ends with exit code 1):
// says so at once and stays on the page.
function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if (CurPageID = wpSelectDir) and not IsUsableFolder(WizardDirValue) then
  begin
    SuppressibleMsgBox(CustomMessage('JfFolderInUse'), mbError, MB_OK, IDOK);
    Result := False;
  end;
end;

// Before anything is copied, whether or not the folder page was shown (a silent install skips it,
// and /DIR= may name another folder): Setup stops with the message (exit code 7 when silent).
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if not IsUsableFolder(ExpandConstant('{app}')) then
    Result := CustomMessage('JfFolderInUse');
end;

// Ready to Install: the folder, for whom, and where the settings stay.
function UpdateReadyMemo(Space, NewLine, MemoUserInfoInfo, MemoDirInfo, MemoTypeInfo,
  MemoComponentsInfo, MemoGroupInfo, MemoTasksInfo: String): String;
var
  ForWhom: String;
begin
  if IsAdminInstallMode then
    ForWhom := CustomMessage('JfForAll')
  else
    ForWhom := CustomMessage('JfForYou');
  Result := MemoDirInfo + NewLine + NewLine + CustomMessage('JfReadyFor') + NewLine + Space + ForWhom
    + NewLine + NewLine + CustomMessage('JfReadyData');
  if MemoTasksInfo <> '' then
    Result := Result + NewLine + NewLine + MemoTasksInfo;
end;

// Ready to Install wraps its long lines (where the settings stay) instead of scrolling sideways.
procedure InitializeWizard;
begin
  WizardForm.ReadyMemo.ScrollBars := ssVertical;
  WizardForm.ReadyMemo.WordWrap := True;
end;

// Whether Inner is Outer or a folder inside it.
function IsSameOrInside(const Inner, Outer: String): Boolean;
begin
  Result := Pos(Lowercase(AddBackslash(Outer)), Lowercase(AddBackslash(Inner))) = 1;
end;

// The folder of the Jellyfesh this Setup moves: at an update, the earlier folder when another one
// was chosen (neither inside the other) and it holds Jellyfesh; else ''.
function MovedFrom: String;
var
  Previous, Chosen: String;
begin
  Result := '';
  Previous := WizardForm.PrevAppDir;
  Chosen := ExpandConstant('{app}');
  if (Previous <> '') and not IsSameOrInside(Previous, Chosen) and not IsSameOrInside(Chosen, Previous)
    and IsJellyfeshFolder(Previous) then
    Result := Previous;
end;

// A move also closes a Jellyfesh still running from the earlier folder (after asking, as for the
// files Setup replaces), so that folder can go.
procedure RegisterExtraCloseApplicationsResources;
var
  Previous: String;
begin
  Previous := MovedFrom;
  if Previous <> '' then
#if Ver < EncodeVer(7, 0, 0)
    RegisterExtraCloseApplicationsResource(False, AddBackslash(Previous) + 'Jellyfesh.exe');
#else
    RegisterExtraCloseApplicationsResource(AddBackslash(Previous) + 'Jellyfesh.exe');
#endif
end;

// After a move, once Jellyfesh is in its new folder: the earlier folder goes (Jellyfesh's folder
// holds only Jellyfesh, see IsUsableFolder). The Start menu shortcut and the entry in Installed
// apps already lead to the new folder; the settings, library and sign-ins stay where they are.
procedure CurStepChanged(CurStep: TSetupStep);
var
  Previous: String;
begin
  if CurStep <> ssPostInstall then
    Exit;
  Previous := MovedFrom;
  if Previous = '' then
    Exit;
  if DelTree(Previous, True, True, True) then
    Log('Moved Jellyfesh: removed the earlier folder ' + Previous)
  else
    Log('Moved Jellyfesh: could not remove all of the earlier folder ' + Previous);
end;
