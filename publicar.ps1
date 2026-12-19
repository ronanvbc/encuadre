<#
  Compila la versión de Windows para publicar en GitHub Releases:
    salida\Encuadre-<versión>-instalador-windows-x64.exe  (instala, actualiza y arranca con Windows)
    salida\Encuadre-<versión>-portable-windows-x64.exe    (sin instalar)
    y su línea en salida\SHA256SUMS.txt

  Uso (desde la raíz del proyecto):  .\publicar.ps1

  - Pasa las pruebas, clippy y el formato antes de compilar.
  - Quita del ejecutable las rutas del equipo de quien compila (usuario de Windows, carpetas),
    que Rust guarda para los mensajes de error, con --remap-path-prefix.
  - Si existe google-cliente.json (o ENCUADRE_GOOGLE_ID/ENCUADRE_GOOGLE_SECRETO), el ejecutable
    incluye Google Drive; si no, sale sin Drive.
  - El instalador necesita Inno Setup 6 (ISCC.exe): winget install --id JRSoftware.InnoSetup --scope user
#>
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

$version = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"(.+)"').Matches[0].Groups[1].Value
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$rustupHome = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $env:USERPROFILE '.rustup' }

Write-Host "Encuadre $version" -ForegroundColor Cyan
cargo fmt --check;                          if ($LASTEXITCODE) { throw 'Formato: ejecuta cargo fmt' }
cargo clippy --all-targets -- -D warnings;  if ($LASTEXITCODE) { throw 'clippy' }
cargo test;                                 if ($LASTEXITCODE) { throw 'pruebas' }

$env:RUSTFLAGS = "--remap-path-prefix=$cargoHome=/cargo --remap-path-prefix=$rustupHome=/rustup --remap-path-prefix=$PSScriptRoot=/encuadre"
try {
    cargo build --release --target-dir target/publicar
    if ($LASTEXITCODE) { throw 'compilación' }
} finally {
    Remove-Item Env:RUSTFLAGS
}

# Comprobación: ninguna ruta del equipo dentro del ejecutable.
# Rutas completas: los métodos de .NET no siguen a Set-Location.
$exe = Join-Path $PSScriptRoot 'target\publicar\release\encuadre.exe'
$texto = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($exe))
foreach ($ruta in @($env:USERPROFILE, $PSScriptRoot)) {
    if ($texto.Contains($ruta)) { throw "El ejecutable contiene la ruta $ruta" }
}

New-Item -ItemType Directory -Force salida | Out-Null
$portable = "Encuadre-$version-portable-windows-x64.exe"
$instalador = "Encuadre-$version-instalador-windows-x64.exe"
Copy-Item $exe "salida/$portable" -Force

# Instalador (Inno Setup)
$iscc = @($env:ISCC,
    (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'),
    (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe')) |
    Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $iscc) { throw 'Falta Inno Setup 6: winget install --id JRSoftware.InnoSetup --scope user' }
& $iscc /Q "/DVersion=$version" "/DOrigen=$PSScriptRoot\target\publicar\release" "$PSScriptRoot\instalador\encuadre.iss"
if ($LASTEXITCODE) { throw 'instalador' }

# SHA256SUMS.txt: se reemplazan solo las líneas de estos archivos (la de Linux, de publicar.sh, se conserva).
$sumas = "$PSScriptRoot/salida/SHA256SUMS.txt"
$nuevas = foreach ($n in @($instalador, $portable)) { "$((Get-FileHash "salida/$n" -Algorithm SHA256).Hash.ToLower())  $n" }
$otras = if (Test-Path $sumas) { @(Get-Content $sumas | Where-Object { $_ -and -not ($_.EndsWith("  $instalador") -or $_.EndsWith("  $portable")) }) } else { @() }
[IO.File]::WriteAllText($sumas, ((@($otras) + $nuevas) -join "`n") + "`n")
Write-Host "Listo: salida\$instalador y salida\$portable" -ForegroundColor Green
$nuevas | ForEach-Object { Write-Host $_ }
