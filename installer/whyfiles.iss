#define MyAppName "whyfiles"
#define MyAppVersion "1.5.2"
#define MyAppPublisher "whyfiles"
#define MyAppExeName "whyfiles.exe"

; Le binaire release est compilé dans C:\wf-target sur cette machine.
#define SrcExe "..\target\release\whyfiles.exe"
#if FileExists("C:\wf-target\release\whyfiles.exe")
  #define SrcExe "C:\wf-target\release\whyfiles.exe"
#endif

[Setup]
AppId={{7B3C2A54-6D2E-4D6B-9A9E-1F0B6F6A0A11}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\whyfiles
DefaultGroupName=whyfiles
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=WhyFiles-Setup
SetupIconFile=assets\whyfiles.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes
RestartApplications=no
VersionInfoVersion=1.5.2.0
VersionInfoDescription=whyfiles - explorateur de fichiers avec tri IA NVIDIA
VersionInfoProductName=whyfiles
VersionInfoProductVersion=1.5.2

[Languages]
Name: "french"; MessagesFile: "compiler:Languages\French.isl"

[Tasks]
Name: "desktopicon"; Description: "Créer un raccourci sur le Bureau"; GroupDescription: "Raccourcis :"; Flags: unchecked

[Files]
Source: "{#SrcExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "assets\whyfiles.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\whyfiles"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\whyfiles.ico"
Name: "{group}\Désinstaller whyfiles"; Filename: "{uninstallexe}"
Name: "{autodesktop}\whyfiles"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\whyfiles.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Lancer whyfiles"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: filesandordirs; Name: "{app}"
