; Rustium installer -- Inno Setup 6 script.
;
; Build it with:  installer\build.ps1
; (or:  "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" installer\rustium.iss)
;
; The resulting setup.exe goes into dist\ and is the file to attach to a GitHub
; release. Every build must end up in the SAME folder, because the launcher looks
; for the exe of the selected version next to itself.
;
; Installs per user (no administrator prompt) into %LOCALAPPDATA%\Rustium, which is
; also where the launcher keeps its config (lang=...) and downloaded updates.

#define MyAppName "Rustium"
#define MyAppVersion "0.5.11"
#define MyAppPublisher "DandiMC"
#define MyAppExeName "Rustium.exe"

[Setup]
AppId={{6C1B9E2A-4F3D-4B7A-9C55-1E8D2A7B3F40}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={localappdata}\Rustium
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=Rustium-{#MyAppVersion}-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\rustium.ico
; Apache 2.0: the licence text travels with every copy, and the page makes the
; attribution visible before the first install.
LicenseFile=..\LICENSE
; Icon of setup.exe itself (the pixel R).
SetupIconFile=..\assets\rustium.ico
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Name it exactly like this so the in-app updater can find and run it.
SetupMutex=RustiumSetupMutex
; Pick the Windows language so a double-click never stops at a language picker:
; the detection alone only preselects the combo, ShowLanguageDialog=no is what
; suppresses the dialog itself.
LanguageDetectionMethod=uilanguage
ShowLanguageDialog=no
UsePreviousLanguage=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
; Keep the `pequeno` profile build in target\x86_64-pc-windows-gnu\pequeno\ before compiling.
Source: "..\target\x86_64-pc-windows-gnu\pequeno\rustium.exe"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\rubydung-rs.exe"; DestDir: "{app}"; Flags: ignoreversion
; Novedades locales: el launcher lee news.txt de su carpeta y las suma al
; historial (una tarjeta por idioma y noticia).
Source: "..\dist\news.txt"; DestDir: "{app}"; Flags: ignoreversion
; One exe per pre-classic build, so the picker can start any of them.
Source: "..\target\x86_64-pc-windows-gnu\pequeno\rd131655.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\rd132328.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\rd20090515.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\rd160052.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\rd161348.exe"; DestDir: "{app}"; Flags: ignoreversion
; Classic private alpha: las cuatro reconstruidas, sin jar propio.
Source: "..\target\x86_64-pc-windows-gnu\pequeno\mc161607.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\mc161616.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\mc161625.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\mc161648.exe"; DestDir: "{app}"; Flags: ignoreversion
; Classic: reconstruidas, conservadas y las continuaciones con liquidos.
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic003a.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic009a.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic010a.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic011a.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic012a.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic012a01.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic012a02.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic012a03.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic013a.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic013a03.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic014a.exe"; DestDir: "{app}"; Flags: ignoreversion
; Familia 0.0.15a: desarrollo, test multijugador y sus dos reuploads.
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic014a08.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic015a.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic015a01.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic015a02.exe"; DestDir: "{app}"; Flags: ignoreversion
; Familia 0.0.16a-0.0.18a: consola, /setspawn, /teleport y niebla indigo.
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic016a.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic016a02.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic017a.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic018a.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic018a02.exe"; DestDir: "{app}"; Flags: ignoreversion
; Familia 0.0.19a-0.0.20a: cristal, esponja, barra rapida, inventario y plantas.
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic019a.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic019a06.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic020a.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic020a02.exe"; DestDir: "{app}"; Flags: ignoreversion
; Familia 0.0.21a-0.0.23a: inventario gris, sonido y menu de opciones.
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic021a.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic022a.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic023a.exe"; DestDir: "{app}"; Flags: ignoreversion
; Survival Test: salud, flechas, mobs, puntos y guardado.
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic024.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic025.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic026.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic027.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic028.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic029.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic02901.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic02902.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic030c.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic030s.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\x86_64-pc-windows-gnu\pequeno\classic03001c.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\rustium.ico"; DestDir: "{app}"; Flags: ignoreversion
; Iconos por build (PNG para la ventana del juego e ICO para accesos directos).
Source: "..\assets\iconos_version\*.png"; DestDir: "{app}\iconos_version"; Flags: ignoreversion
Source: "..\assets\iconos_version\*.ico"; DestDir: "{app}\iconos_version"; Flags: ignoreversion
; Apache 2.0 asks for the licence and the attribution notice to be handed to
; every recipient, so they are installed next to the executables.
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE"; Flags: ignoreversion
Source: "..\NOTICE"; DestDir: "{app}"; Flags: ignoreversion

[Registry]
; Asociacion de archivos .rustium: doble clic abre el launcher con ese archivo.
Root: HKCU; Subkey: "Software\Classes\.rustium"; ValueType: string; ValueData: "Rustium.Servidor"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Rustium.Servidor"; ValueType: string; ValueData: "Archivo de servidor de Rustium"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Rustium.Servidor\DefaultIcon"; ValueType: string; ValueData: "{app}\rustium.ico,0"
Root: HKCU; Subkey: "Software\Classes\Rustium.Servidor\shell\open\command"; ValueType: string; ValueData: """{app}\{#MyAppExeName}"" ""%1"""

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\rustium.ico"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\rustium.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#MyAppName}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: filesandordirs; Name: "{localappdata}\Rustium\update"
