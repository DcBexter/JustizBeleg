; Installiert ohne Administratorrechte in das Benutzerprofil, dort kann sich das Programm selbst aktualisieren.
#define Exe "..\target\release\justizbeleg.exe"

[Setup]
AppId={{1FA26089-DF71-458C-82B9-4C88EC5D3B33}
AppName=JustizBeleg
AppVersion={#GetVersionNumbersString(Exe)}
AppPublisher=DcBexter
AppPublisherURL=https://github.com/DcBexter/JustizBeleg
UninstallDisplayName=JustizBeleg
UninstallDisplayIcon={app}\JustizBeleg.exe
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
DefaultDirName={autopf}\JustizBeleg
DisableDirPage=yes
DisableProgramGroupPage=yes
SetupIconFile=..\assets\symbol.ico
WizardStyle=modern
SolidCompression=yes
OutputDir=..\dist
OutputBaseFilename=JustizBeleg-Setup

[Languages]
Name: "de"; MessagesFile: "compiler:Languages\German.isl"

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "JustizBeleg.exe"

[Icons]
Name: "{autoprograms}\JustizBeleg"; Filename: "{app}\JustizBeleg.exe"
Name: "{autodesktop}\JustizBeleg"; Filename: "{app}\JustizBeleg.exe"

[Run]
Filename: "{app}\JustizBeleg.exe"; Description: "JustizBeleg starten"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\JustizBeleg.exe.alt"
