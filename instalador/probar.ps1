<#
  Prueba del instalador de Windows: instalar encima de una versión anterior abierta, arranque con
  Windows, cerrar la versión abierta al actualizar, recordar las opciones y desinstalar.

  Usa la variante /DPRUEBA (otro AppId, otra carpeta y otro valor de arranque), así que no toca una
  instalación real de Encuadre ni cierra las copias abiertas del usuario.

  Uso (después de publicar.ps1):  .\instalador\probar.ps1
#>
param([string]$Origen = "$PSScriptRoot\..\target\publicar\release")
$ErrorActionPreference = 'Stop'
$S = Join-Path ([IO.Path]::GetTempPath()) 'encuadre-prueba-instalador'
Remove-Item $S -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $S | Out-Null
$iscc = @($env:ISCC, "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe") |
    Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
$version = (Select-String -Path "$PSScriptRoot\..\Cargo.toml" -Pattern '^version\s*=\s*"(.+)"').Matches[0].Groups[1].Value
$app = "$env:LOCALAPPDATA\Programs\EncuadrePrueba"
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$unins = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{6F0C2D57-0E5B-4B83-9E39-7C1A4B7E2F11}_is1'
$acceso = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Encuadre (prueba).lnk"
$datos = "$S\inst-datos"
if (Test-Path $app) { throw "Ya existe ${app}: bórralo antes de probar" }
# Antes de la 0.1.3, `encuadre --salir` cerraba cualquier copia abierta, también la del usuario.
$exePrueba = Get-Item (Join-Path $Origen 'encuadre.exe')
if ([version]$exePrueba.VersionInfo.ProductVersion -lt [version]'0.1.3') {
    throw "El ejecutable de $Origen es anterior a la 0.1.3 y cerraría el Encuadre del usuario: compílalo de nuevo"
}
# Copias de Encuadre del usuario abiertas ahora: deben seguir abiertas al terminar.
$delUsuario = @(Get-Process encuadre -ErrorAction SilentlyContinue)
function ok($cond, $texto) { if ($cond) { Write-Host "OK   $texto" } else { Write-Host "FALLO $texto" -ForegroundColor Red; $script:fallos++ } }
$fallos = 0
# Todas las copias de Encuadre de la prueba (y el `--salir` que lanza el instalador) usan esta carpeta
# de datos; así sus señales llevan otro nombre y nunca cierran la copia que el usuario tiene abierta.
$env:ENCUADRE_RS_DATOS = $datos
function instalar($exe, $extra = @()) {
    $p = Start-Process $exe -ArgumentList (@('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/SP-', '/LANG=es') + $extra) -PassThru -Wait
    return $p.ExitCode
}

# 1. Versión «antigua» falsa: un encuadre.exe que no entiende --salir (copia de ping.exe).
New-Item -ItemType Directory -Force "$S\inst-viejo" | Out-Null
Copy-Item "$env:WINDIR\System32\PING.EXE" "$S\inst-viejo\encuadre.exe" -Force
& $iscc /Q /DPRUEBA /DVersion=0.0.9 "/DOrigen=$S\inst-viejo" "/O$S\inst-prueba" /FViejo-0.0.9 "$PSScriptRoot\encuadre.iss"
if ($LASTEXITCODE) { throw 'ISCC (versión antigua)' }
& $iscc /Q /DPRUEBA "/DVersion=$version" "/DOrigen=$Origen" "/O$S\inst-prueba" /FNuevo "$PSScriptRoot\encuadre.iss"
if ($LASTEXITCODE) { throw 'ISCC (versión nueva)' }
ok ((instalar "$S\inst-prueba\Viejo-0.0.9.exe") -eq 0) 'instala la versión antigua'
$viejo = Start-Process "$app\encuadre.exe" -ArgumentList '-n 600 127.0.0.1' -WindowStyle Hidden -PassThru
Start-Sleep 1
ok (-not $viejo.HasExited) 'la versión antigua está abierta'

# 2. Actualizar a la nueva: debe cerrar la antigua y sustituirla.
ok ((instalar "$S\inst-prueba\Nuevo.exe") -eq 0) 'instala la nueva encima'
Start-Sleep 1
ok ($viejo.HasExited) 'cerró la versión antigua'
ok ((Get-Item "$app\encuadre.exe").VersionInfo.ProductVersion -eq $version) 'el ejecutable es la versión nueva'
ok ((Get-ItemProperty $run).EncuadrePrueba -eq "`"$app\encuadre.exe`" --inicio") 'arranca al encender el equipo (--inicio)'
ok ((Get-ItemProperty $unins).DisplayVersion -eq $version) 'aparece en Aplicaciones con la versión nueva'
ok (Test-Path $acceso) 'acceso en el menú Inicio'

# 3. Con la nueva abierta, reinstalar: debe cerrarla pidiéndoselo (--salir), no a la fuerza.
Remove-Item $datos -Recurse -Force -ErrorAction SilentlyContinue
$nuevo = Start-Process "$app\encuadre.exe" -ArgumentList '--inicio' -PassThru
Start-Sleep 3
ok (-not $nuevo.HasExited) 'la nueva arrancó con --inicio'
$registro = Get-Content "$datos\registro.log" -Raw -ErrorAction SilentlyContinue
ok ($registro -match "Encuadre $([regex]::Escape($version)) iniciado") 'registro: iniciada'
ok ((instalar "$S\inst-prueba\Nuevo.exe" @('/MERGETASKS=!inicio')) -eq 0) 'reinstala sin «iniciar al encender»'
Start-Sleep 1
ok ($nuevo.HasExited) 'cerró la nueva abierta'
$registro = Get-Content "$datos\registro.log" -Raw
ok ($registro -match 'Cierre pedido por el instalador') 'se cerró de forma ordenada (--salir)'
ok ($null -eq (Get-ItemProperty $run).EncuadrePrueba) 'desmarcar la opción quita el arranque'
ok ((instalar "$S\inst-prueba\Nuevo.exe") -eq 0) 'reinstala sin indicar opciones'
ok ($null -eq (Get-ItemProperty $run).EncuadrePrueba) 'recuerda que se desmarcó (no lo reactiva sin preguntar)'
ok ((instalar "$S\inst-prueba\Nuevo.exe" @('/MERGETASKS=inicio')) -eq 0) 'reinstala marcando la opción'
ok ($null -ne (Get-ItemProperty $run).EncuadrePrueba) 'el arranque vuelve'

# 4. Desinstalar.
Start-Process "$app\unins000.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
for ($i = 0; $i -lt 30 -and (Test-Path "$app\encuadre.exe"); $i++) { Start-Sleep 1 }
Start-Sleep 2
ok (-not (Test-Path "$app\encuadre.exe")) 'desinstalado: sin ejecutable'
ok ($null -eq (Get-ItemProperty $run).EncuadrePrueba) 'desinstalado: sin arranque'
ok (-not (Test-Path $unins)) 'desinstalado: fuera de Aplicaciones'
ok (-not (Test-Path $acceso)) 'desinstalado: sin acceso en el menú'

# El Encuadre real del usuario no se tocó.
foreach ($p in $delUsuario) { ok (-not $p.HasExited) "la copia del usuario sigue abierta ($($p.Path))" }
Remove-Item Env:ENCUADRE_RS_DATOS
Remove-Item $S -Recurse -Force -ErrorAction SilentlyContinue
Write-Host "Fallos: $fallos"
exit $fallos
