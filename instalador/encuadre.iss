; Instalador de Encuadre para Windows (Inno Setup 6).
; Lo genera publicar.ps1, que pasa la versión y la carpeta del ejecutable:
;   ISCC /DVersion=0.1.2 /DOrigen=<carpeta con encuadre.exe> instalador\encuadre.iss
;
; - Instalación por usuario, sin permisos de administrador, en %LOCALAPPDATA%\Programs\Encuadre.
; - Si ya hay una versión (también la antigua en C#), la cierra y la sustituye.
; - Arranca con Windows (opción marcada por defecto) y se abre al terminar.
; - Con /DPRUEBA se compila una variante aislada para las pruebas automáticas: otro AppId, otra
;   carpeta y otro nombre en el registro, y solo cierra procesos de su propia carpeta.

#ifndef Version
  #define Version "0.0.0"
#endif
#ifndef Origen
  #define Origen "..\target\release"
#endif

#ifdef PRUEBA
  #define Id "{{6F0C2D57-0E5B-4B83-9E39-7C1A4B7E2F11}"
  #define Nombre "Encuadre (prueba)"
  #define Carpeta "EncuadrePrueba"
  #define ValorInicio "EncuadrePrueba"
#else
  ; El AppId es el mismo que el de la versión anterior en C#: así Windows trata esto como una
  ; actualización y sustituye la versión antigua. No cambiarlo nunca.
  #define Id "{{A1645AB2-7B18-4AE0-BA0A-3C688CD97452}"
  #define Nombre "Encuadre"
  #define Carpeta "Encuadre"
  #define ValorInicio "Encuadre"
#endif

[Setup]
AppId={#Id}
AppName={#Nombre}
AppVersion={#Version}
AppVerName={#Nombre} {#Version}
AppPublisher=Ronald Rodriguez O.
AppPublisherURL=https://github.com/ronanvbc/encuadre
AppSupportURL=https://github.com/ronanvbc/encuadre/issues
AppUpdatesURL=https://github.com/ronanvbc/encuadre/releases
AppComments=Capturas de pantalla: anotar, censurar y compartir. Sin telemetría
AppCopyright=Copyright (c) 2026 Ronald Rodriguez O. Licencia GPL-3.0-or-later
VersionInfoVersion={#Version}
VersionInfoDescription=Instalador de Encuadre
VersionInfoProductName=Encuadre
LicenseFile=..\LICENSE
PrivilegesRequired=lowest
DefaultDirName={autopf}\{#Carpeta}
DisableDirPage=auto
DisableProgramGroupPage=yes
DisableReadyPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
; Encuadre se cierra desde [Code] (antes de copiar), sin preguntar.
CloseApplications=no
SetupIconFile=..\recursos\encuadre.ico
UninstallDisplayIcon={app}\encuadre.exe
UninstallDisplayName={#Nombre}
OutputDir=..\salida
OutputBaseFilename=Encuadre-{#Version}-instalador-windows-x64
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ShowLanguageDialog=auto

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
es.IniciarConWindows=Iniciar Encuadre al encender el equipo
en.IniciarConWindows=Start Encuadre when the computer starts
es.Opciones=Opciones:
en.Opciones=Options:
es.BorrarDatos=¿Borrar también los datos de Encuadre (registro y configuración)?%n%nLas capturas guardadas en tus carpetas no se tocan.
en.BorrarDatos=Also delete Encuadre's data (log and settings)?%n%nScreenshots saved in your folders are not touched.

[Tasks]
; Los mismos nombres que en el instalador anterior: al actualizar se recuerdan las opciones elegidas.
Name: "inicio"; Description: "{cm:IniciarConWindows}"; GroupDescription: "{cm:Opciones}"
Name: "escritorio"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#Origen}\encuadre.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#Nombre}"; Filename: "{app}\encuadre.exe"
Name: "{autodesktop}\{#Nombre}"; Filename: "{app}\encuadre.exe"; Tasks: escritorio

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "{#ValorInicio}"; ValueData: """{app}\encuadre.exe"" --inicio"; Tasks: inicio; Flags: uninsdeletevalue

[Run]
Filename: "{app}\encuadre.exe"; Description: "{cm:LaunchProgram,Encuadre}"; Flags: nowait postinstall skipifsilent

[Code]
const
  MUTEX_NUEVO = 'Local\EncuadreRs.Instancia';
  MUTEX_ANTIGUO = 'Local\Encuadre.Instancia';  { versión anterior en C# }

function Abierto(): Boolean;
begin
#ifdef PRUEBA
  Result := False;  { en las pruebas no se miran las instancias reales del usuario }
#else
  Result := CheckForMutexes(MUTEX_NUEVO) or CheckForMutexes(MUTEX_ANTIGUO);
#endif
end;

procedure Esperar(Milisegundos: Integer);
var
  Pasado: Integer;
begin
  Pasado := 0;
  while Abierto() and (Pasado < Milisegundos) do
  begin
    Sleep(200);
    Pasado := Pasado + 200;
  end;
end;

{ Cierra Encuadre si está abierto: primero se le pide (`encuadre --salir`, desde la 0.1.2) y, si
  sigue abierto (versiones anteriores o la de C#), se cierra a la fuerza. }
procedure CerrarEncuadre(Ejecutable: String);
var
  Codigo: Integer;
begin
  if FileExists(Ejecutable) then
    Exec(Ejecutable, '--salir', '', SW_HIDE, ewWaitUntilTerminated, Codigo);
#ifdef PRUEBA
  Sleep(1500);
  Exec('powershell.exe', '-NoProfile -Command "Get-Process encuadre -ErrorAction SilentlyContinue | Where-Object { $_.Path -like ''' +
       ExpandConstant('{app}') + '\*'' } | Stop-Process -Force"', '', SW_HIDE, ewWaitUntilTerminated, Codigo);
#else
  Esperar(4000);
  if Abierto() then
  begin
    Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM encuadre.exe', '', SW_HIDE, ewWaitUntilTerminated, Codigo);
    Esperar(4000);
  end;
#endif
  Sleep(300);  { que Windows suelte el archivo }
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  ExtractTemporaryFile('encuadre.exe');
  CerrarEncuadre(ExpandConstant('{tmp}\encuadre.exe'));
  Result := '';
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  { Si al actualizar se desmarca «Iniciar al encender», quitar el arranque que hubiera. }
  if (CurStep = ssPostInstall) and not WizardIsTaskSelected('inicio') then
    RegDeleteValue(HKEY_CURRENT_USER, 'Software\Microsoft\Windows\CurrentVersion\Run', '{#ValorInicio}');
end;

function InitializeUninstall(): Boolean;
begin
  CerrarEncuadre(ExpandConstant('{app}\encuadre.exe'));
  Result := True;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Nuevos, Antiguos: String;
begin
  if CurUninstallStep = usPostUninstall then
  begin
    RegDeleteValue(HKEY_CURRENT_USER, 'Software\Microsoft\Windows\CurrentVersion\Run', '{#ValorInicio}');
#ifndef PRUEBA
    Nuevos := ExpandConstant('{userappdata}\EncuadreRs');
    Antiguos := ExpandConstant('{userappdata}\Encuadre');  { de la versión en C# }
    if DirExists(Nuevos) or DirExists(Antiguos) then
      if SuppressibleMsgBox(CustomMessage('BorrarDatos'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES then
      begin
        DelTree(Nuevos, True, True, True);
        DelTree(Antiguos, True, True, True);
      end;
#endif
  end;
end;
