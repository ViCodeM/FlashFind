; Instalador de FlashFind para Windows (Inno Setup 7).
; Desarrollado por Ing. Víctor Maldonado.
;
; No se compila a mano: `instalador\construir.ps1` compila el programa en
; release y le pasa la versión del Cargo.toml.
;
; Instala la barra, el servicio que indexa y la línea de comandos en
; C:\Program Files\FlashFind (fijo: el servicio corre como el sistema y solo
; debe ejecutarse desde una carpeta que un usuario normal no pueda cambiar).

#ifndef Version
  #error Falta la versión: usa instalador\construir.ps1
#endif

#define Raiz ".."

[Setup]
; El mismo AppId siempre: así una versión nueva actualiza a la anterior.
AppId={{79810701-8ECB-40BF-985C-688C9A4D4B7D}
AppName=FlashFind
AppVersion={#Version}
AppVerName=FlashFind {#Version}
AppPublisher=Ing. Víctor Maldonado
AppCopyright=Desarrollado por Ing. Víctor Maldonado
VersionInfoVersion={#Version}
VersionInfoDescription=Instalador de FlashFind
DefaultDirName={autopf}\FlashFind
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableWelcomePage=no
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
; Claro u oscuro según Windows; sin la imagen grande, solo el icono.
WizardStyle=modern dynamic
WizardImageFile=
WizardSmallImageFile={#Raiz}\recursos\icono\flashfind-instalador.png
SetupIconFile={#Raiz}\recursos\icono\flashfind.ico
UninstallDisplayIcon={app}\flashfind-ventana.exe
UninstallDisplayName=FlashFind
OutputDir={#Raiz}\target\instalador
OutputBaseFilename=FlashFind-{#Version}-instalar
Compression=lzma2/max
SolidCompression=yes
; El arranque con Windows va en la cuenta del usuario (HKCU), igual que la
; opción del menú del icono.
UsedUserAreasWarning=no

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Messages]
es.WelcomeLabel2=Se instalará [name/ver] en este equipo.%n%nBusca archivos y carpetas al instante en todas tus unidades. Se abre con Ctrl+Shift+K y queda junto al reloj.%n%nDesarrollado por Ing. Víctor Maldonado.

[Tasks]
Name: "inicio"; Description: "Iniciar FlashFind con Windows (queda junto al reloj, sin ventana)"
Name: "menu"; Description: "Buscar con FlashFind desde el clic derecho del Explorador"
Name: "escritorio"; Description: "Crear un acceso en el escritorio"; Flags: unchecked

[Files]
Source: "{#Raiz}\target\release\flashfind-ventana.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Raiz}\target\release\flashfind-servicio.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Raiz}\target\release\flashfind.exe"; DestDir: "{app}"; Flags: ignoreversion
; La licencia de los iconos de archivos (Material Icon Theme, MIT).
Source: "{#Raiz}\crates\ventana\iconos-lenguajes\LICENSE"; DestDir: "{app}"; DestName: "licencia-iconos.txt"; Flags: ignoreversion
; La de las gramáticas de colores del código (pysyntect, MIT).
Source: "{#Raiz}\crates\ventana\sintaxis\LICENSE-pysyntect"; DestDir: "{app}"; DestName: "licencia-gramaticas.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\FlashFind"; Filename: "{app}\flashfind-ventana.exe"; Comment: "Buscar archivos y carpetas al instante"
Name: "{autodesktop}\FlashFind"; Filename: "{app}\flashfind-ventana.exe"; Comment: "Buscar archivos y carpetas al instante"; Tasks: escritorio

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "FlashFind"; ValueData: """{app}\flashfind-ventana.exe"" --escondido"; Tasks: inicio

; Clic derecho del Explorador. En Windows 11 aparece en «Mostrar más opciones».
; Sobre una carpeta, sobre una unidad y en el fondo de una carpeta abierta:
Root: HKCU; Subkey: "Software\Classes\Directory\shell\FlashFind"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Buscar aquí con FlashFind"; Flags: uninsdeletekey; Tasks: menu
Root: HKCU; Subkey: "Software\Classes\Directory\shell\FlashFind"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\flashfind-ventana.exe"",0"; Tasks: menu
Root: HKCU; Subkey: "Software\Classes\Directory\shell\FlashFind\command"; ValueType: string; ValueName: ""; ValueData: """{app}\flashfind-ventana.exe"" --buscar-en ""%1"""; Tasks: menu
Root: HKCU; Subkey: "Software\Classes\Drive\shell\FlashFind"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Buscar aquí con FlashFind"; Flags: uninsdeletekey; Tasks: menu
Root: HKCU; Subkey: "Software\Classes\Drive\shell\FlashFind"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\flashfind-ventana.exe"",0"; Tasks: menu
Root: HKCU; Subkey: "Software\Classes\Drive\shell\FlashFind\command"; ValueType: string; ValueName: ""; ValueData: """{app}\flashfind-ventana.exe"" --buscar-en ""%1"""; Tasks: menu
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\FlashFind"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Buscar aquí con FlashFind"; Flags: uninsdeletekey; Tasks: menu
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\FlashFind"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\flashfind-ventana.exe"",0"; Tasks: menu
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\FlashFind\command"; ValueType: string; ValueName: ""; ValueData: """{app}\flashfind-ventana.exe"" --buscar-en ""%V"""; Tasks: menu
; Sobre un archivo: un submenú con las búsquedas.
Root: HKCU; Subkey: "Software\Classes\*\shell\FlashFind"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Buscar con FlashFind"; Flags: uninsdeletekey; Tasks: menu
Root: HKCU; Subkey: "Software\Classes\*\shell\FlashFind"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\flashfind-ventana.exe"",0"; Tasks: menu
Root: HKCU; Subkey: "Software\Classes\*\shell\FlashFind"; ValueType: string; ValueName: "SubCommands"; ValueData: ""; Tasks: menu
Root: HKCU; Subkey: "Software\Classes\*\shell\FlashFind\shell\1"; ValueType: string; ValueName: "MUIVerb"; ValueData: "En su carpeta"; Tasks: menu
Root: HKCU; Subkey: "Software\Classes\*\shell\FlashFind\shell\1\command"; ValueType: string; ValueName: ""; ValueData: """{app}\flashfind-ventana.exe"" --su-carpeta ""%1"""; Tasks: menu
Root: HKCU; Subkey: "Software\Classes\*\shell\FlashFind\shell\2"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Con el mismo nombre"; Tasks: menu
Root: HKCU; Subkey: "Software\Classes\*\shell\FlashFind\shell\2\command"; ValueType: string; ValueName: ""; ValueData: """{app}\flashfind-ventana.exe"" --mismo-nombre ""%1"""; Tasks: menu
Root: HKCU; Subkey: "Software\Classes\*\shell\FlashFind\shell\3"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Del mismo tipo"; Tasks: menu
Root: HKCU; Subkey: "Software\Classes\*\shell\FlashFind\shell\3\command"; ValueType: string; ValueName: ""; ValueData: """{app}\flashfind-ventana.exe"" --mismo-tipo ""%1"""; Tasks: menu
Root: HKCU; Subkey: "Software\Classes\*\shell\FlashFind\shell\4"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Duplicados (mismo nombre y tamaño)"; Tasks: menu
Root: HKCU; Subkey: "Software\Classes\*\shell\FlashFind\shell\4\command"; ValueType: string; ValueName: ""; ValueData: """{app}\flashfind-ventana.exe"" --duplicados ""%1"""; Tasks: menu

[Run]
; Instala el servicio o, si ya estaba, lo actualiza conservando su índice.
Filename: "{app}\flashfind-servicio.exe"; Parameters: "instalar"; StatusMsg: "Preparando el servicio de búsqueda…"; Flags: runhidden waituntilterminated
; Como el usuario, no como administrador.
Filename: "{app}\flashfind-ventana.exe"; Description: "Abrir FlashFind ahora"; Flags: nowait postinstall skipifsilent runasoriginaluser

[UninstallRun]
; Primero se le pide a la barra que se cierre (guarda su lugar), luego se
; quita el servicio y su índice. Los archivos los borra el desinstalador.
Filename: "{app}\flashfind-ventana.exe"; Parameters: "--salir"; RunOnceId: "CerrarBarra"; Flags: runhidden waituntilterminated
Filename: "{app}\flashfind-servicio.exe"; Parameters: "desinstalar --solo-servicio"; RunOnceId: "QuitarServicio"; Flags: runhidden waituntilterminated

[UninstallDelete]
; Dónde quedó la barra y el atajo elegido.
Type: filesandordirs; Name: "{userappdata}\FlashFind"
; La búsqueda que dejó el clic derecho, si quedó sin atender.
Type: files; Name: "{localappdata}\FlashFind\encargo.txt"

[Code]
const
  ARRANQUE = 'Software\Microsoft\Windows\CurrentVersion\Run';

{ Antes de copiar: se cierra la barra pidiéndoselo (nunca a la fuerza) y se
  detiene el servicio, para poder reemplazar sus programas. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Codigo: Integer;
  Barra: String;
begin
  Barra := ExpandConstant('{app}\flashfind-ventana.exe');
  if FileExists(Barra) then
    Exec(Barra, '--salir', '', SW_HIDE, ewWaitUntilTerminated, Codigo);
  Exec(ExpandConstant('{sys}\net.exe'), 'stop FlashFind', '', SW_HIDE, ewWaitUntilTerminated, Codigo);
  Result := '';
end;

{ Al desinstalar, también se quita el arranque con Windows aunque se haya
  prendido después desde el menú del icono. }
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    RegDeleteValue(HKCU, ARRANQUE, 'FlashFind');
end;
