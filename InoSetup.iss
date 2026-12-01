; Inno Setup script for the Rust version. Build the app first with build.bat.
; Open this file in Inno Setup Compiler and press Compile.

#define MyAppName "Phần mềm Panel thí nghiệm"
#define MyAppVersion "3.0.0"
#define MyAppPublisher "Monkez-TienDe"
#define MyAppURL "https://www.example.com/"
#define MyAppExeName "BMTT-PanelTN.exe"
#define BuildDir AddBackslash(SourcePath) + "dist\BMTT-PanelTN-v" + MyAppVersion

[Setup]
; Same AppId as version 2.0 so that the installer upgrades the old installation.
AppId={{A68686C5-85D6-4DF6-9D7F-B8729126807D}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
DefaultDirName={autopf}\{#MyAppName}
DisableProgramGroupPage=yes
OutputDir={#SourcePath}dist
OutputBaseFilename=Cai-dat-Panel-thi-nghiem-v{#MyAppVersion}
SetupIconFile={#SourcePath}assets\app.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Dirs]
; Shared, writable data (lessons edited by teachers, progress, test history) for every Windows user.
; The program seeds it from {app}\data on first start and later only adds lessons that are new.
Name: "{commonappdata}\BMTT-PanelTN"; Permissions: users-modify; Flags: uninsneveruninstall

[Files]
Source: "{#BuildDir}\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BuildDir}\data\*"; DestDir: "{app}\data"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
