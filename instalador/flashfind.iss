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
#ifndef Huella
  #error Falta la huella de la firma del menú: usa instalador\construir.ps1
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
; Avisa a las terminales nuevas que el PATH cambió.
ChangesEnvironment=yes

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Messages]
es.WelcomeLabel2=Se instalará [name/ver] en este equipo.%n%nBusca archivos y carpetas al instante en todas tus unidades. Se abre con Ctrl+Shift+K y queda junto al reloj.%n%nDesarrollado por Ing. Víctor Maldonado.

[Tasks]
Name: "inicio"; Description: "Iniciar FlashFind con Windows (queda junto al reloj, sin ventana)"
Name: "menu"; Description: "Buscar con FlashFind desde el clic derecho del Explorador"
Name: "escritorio"; Description: "Crear un acceso en el escritorio"; Flags: unchecked
Name: "terminal"; Description: "Usar «flashfind» desde cualquier terminal (lo agrega al PATH)"

[Files]
Source: "{#Raiz}\target\release\flashfind-ventana.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Raiz}\target\release\flashfind-servicio.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Raiz}\target\release\flashfind.exe"; DestDir: "{app}"; Flags: ignoreversion
; La licencia de los iconos de archivos (Material Icon Theme, MIT).
Source: "{#Raiz}\crates\ventana\iconos-lenguajes\LICENSE"; DestDir: "{app}"; DestName: "licencia-iconos.txt"; Flags: ignoreversion
; La de las gramáticas de colores del código (pysyntect, MIT).
Source: "{#Raiz}\crates\ventana\sintaxis\LICENSE-pysyntect"; DestDir: "{app}"; DestName: "licencia-gramaticas.txt"; Flags: ignoreversion
; El clic derecho en el menú corto de Windows 11: la biblioteca, su paquete
; firmado, el certificado público de esa firma y quien lo registra.
Source: "{#Raiz}\target\release\flashfind_menu.dll"; DestDir: "{app}"; Flags: ignoreversion uninsrestartdelete
Source: "{#Raiz}\target\menu-windows11\FlashFind-menu.msix"; DestDir: "{app}\menu"; Flags: ignoreversion
Source: "{#Raiz}\target\menu-windows11\flashfind-menu.cer"; DestDir: "{app}\menu"; Flags: ignoreversion
Source: "{#Raiz}\instalador\menu-windows11\menu.ps1"; DestDir: "{app}\menu"; Flags: ignoreversion
; mpv, el reproductor de los videos de la vista previa (trae ffmpeg; GPL,
; programa aparte). Lo descarga construir.ps1 en target\mpv.
Source: "{#Raiz}\target\mpv\mpv.exe"; DestDir: "{app}\mpv"; Flags: ignoreversion
Source: "{#Raiz}\target\mpv\mpv\fonts.conf"; DestDir: "{app}\mpv\mpv"; Flags: ignoreversion
Source: "{#Raiz}\instalador\mpv\LEEME-mpv.txt"; DestDir: "{app}\mpv"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\FlashFind"; Filename: "{app}\flashfind-ventana.exe"; Comment: "Buscar archivos y carpetas al instante"
Name: "{autodesktop}\FlashFind"; Filename: "{app}\flashfind-ventana.exe"; Comment: "Buscar archivos y carpetas al instante"; Tasks: escritorio

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "FlashFind"; ValueData: """{app}\flashfind-ventana.exe"" --escondido"; Tasks: inicio

; Clic derecho del Explorador por el registro (el menú clásico). En Windows 11,
; si el paquete del menú corto se registra, menu.ps1 quita las entradas de
; archivos y carpetas para no repetir la opción; si falla, se quedan éstas.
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
; Windows 11: el clic derecho también en el menú corto. Se confía en la
; firma propia del paquete y se registra para el usuario (no como admin).
Filename: "{sys}\certutil.exe"; Parameters: "-f -addstore TrustedPeople ""{app}\menu\flashfind-menu.cer"""; StatusMsg: "Agregando FlashFind al clic derecho…"; Flags: runhidden waituntilterminated; Tasks: menu; Check: EsWindows11
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\menu\menu.ps1"" registrar"; StatusMsg: "Agregando FlashFind al clic derecho…"; Flags: runhidden waituntilterminated runasoriginaluser; Tasks: menu; Check: EsWindows11
; Como el usuario, no como administrador.
Filename: "{app}\flashfind-ventana.exe"; Description: "Abrir FlashFind ahora"; Flags: nowait postinstall skipifsilent runasoriginaluser
; Al actualizarse solo (sin ventanas, /REABRIR=1), FlashFind se vuelve a abrir.
Filename: "{app}\flashfind-ventana.exe"; Flags: nowait runasoriginaluser; Check: PidioReabrir

[UninstallRun]
; Primero se le pide a la barra que se cierre (guarda su lugar), luego se
; quita el servicio y su índice. Los archivos los borra el desinstalador.
Filename: "{app}\flashfind-ventana.exe"; Parameters: "--salir"; RunOnceId: "CerrarBarra"; Flags: runhidden waituntilterminated
Filename: "{app}\flashfind-servicio.exe"; Parameters: "desinstalar --solo-servicio"; RunOnceId: "QuitarServicio"; Flags: runhidden waituntilterminated
; El clic derecho del menú corto de Windows 11 y la confianza en su firma.
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\menu\menu.ps1"" quitar"; RunOnceId: "QuitarMenu"; Flags: runhidden waituntilterminated; Check: EsWindows11
Filename: "{sys}\certutil.exe"; Parameters: "-delstore TrustedPeople {#Huella}"; RunOnceId: "QuitarFirma"; Flags: runhidden waituntilterminated; Check: EsWindows11

[UninstallDelete]
; Dónde quedó la barra y el atajo elegido.
Type: filesandordirs; Name: "{userappdata}\FlashFind"
; La búsqueda que dejó el clic derecho, si quedó sin atender.
Type: files; Name: "{localappdata}\FlashFind\encargo.txt"

[Code]
const
  ARRANQUE = 'Software\Microsoft\Windows\CurrentVersion\Run';
  ENTORNO = 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment';

{ El PATH del equipo, con «;» al principio y al final para comparar entradas enteras. }
function PathConPuntos(var Path: String): Boolean;
begin
  Result := RegQueryStringValue(HKLM, ENTORNO, 'Path', Path);
  Path := ';' + Path + ';';
end;

{ La carpeta de FlashFind entra al PATH una sola vez, al final. }
procedure AgregarAlPath;
var
  Path, Carpeta: String;
begin
  Carpeta := ExpandConstant('{app}');
  if not PathConPuntos(Path) then
    Exit;
  if Pos(';' + Uppercase(Carpeta) + ';', Uppercase(Path)) > 0 then
    Exit;
  Path := Copy(Path, 2, Length(Path) - 2);
  if (Path <> '') and (Path[Length(Path)] <> ';') then
    Path := Path + ';';
  RegWriteExpandStringValue(HKLM, ENTORNO, 'Path', Path + Carpeta);
end;

{ Quita la carpeta del PATH sin tocar las demás entradas. }
procedure QuitarDelPath;
var
  Path, Carpeta: String;
  Donde: Integer;
begin
  Carpeta := ExpandConstant('{app}');
  if not PathConPuntos(Path) then
    Exit;
  Donde := Pos(';' + Uppercase(Carpeta) + ';', Uppercase(Path));
  if Donde = 0 then
    Exit;
  Delete(Path, Donde, Length(Carpeta) + 1);
  Path := Copy(Path, 2, Length(Path) - 2);
  RegWriteExpandStringValue(HKLM, ENTORNO, 'Path', Path);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
    if WizardIsTaskSelected('terminal') then
      AgregarAlPath
    else
      QuitarDelPath;
end;

{ La actualización automática lo pide: volver a abrir FlashFind al terminar. }
function PidioReabrir: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:REABRIR|0}') = '1');
end;

{ El menú corto del clic derecho existe desde Windows 11 (compilación 22000). }
function EsWindows11: Boolean;
var
  Version: TWindowsVersion;
begin
  GetWindowsVersionEx(Version);
  Result := Version.Build >= 22000;
end;

{ Quita el paquete del menú de una instalación anterior, para poder
  reemplazar su biblioteca (si se pidió, se vuelve a registrar al final). }
procedure QuitarMenuAnterior;
var
  Codigo: Integer;
  Script: String;
begin
  Script := ExpandConstant('{app}\menu\menu.ps1');
  if EsWindows11 and FileExists(Script) then
    Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
      '-NoProfile -ExecutionPolicy Bypass -File "' + Script + '" quitar',
      '', SW_HIDE, ewWaitUntilTerminated, Codigo);
end;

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
  QuitarMenuAnterior;
  Result := '';
end;

{ Al desinstalar, también se quita el arranque con Windows aunque se haya
  prendido después desde el menú del icono. }
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    QuitarDelPath;
  if CurUninstallStep = usPostUninstall then
    RegDeleteValue(HKCU, ARRANQUE, 'FlashFind');
end;
