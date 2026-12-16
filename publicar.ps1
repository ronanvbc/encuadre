<#
  Compila la versión para publicar en GitHub Releases:
    salida\Encuadre-<versión>-windows-x64.exe  y  salida\SHA256SUMS.txt

  Uso (desde la raíz del proyecto):  .\publicar.ps1

  - Pasa las pruebas, clippy y el formato antes de compilar.
  - Quita del ejecutable las rutas del equipo de quien compila (usuario de Windows, carpetas),
    que Rust guarda para los mensajes de error, con --remap-path-prefix.
  - Si existe google-cliente.json (o ENCUADRE_GOOGLE_ID/ENCUADRE_GOOGLE_SECRETO), el ejecutable
    incluye Google Drive; si no, sale sin Drive.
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

$nombre = "Encuadre-$version-windows-x64.exe"
New-Item -ItemType Directory -Force salida | Out-Null
Copy-Item target/publicar/release/encuadre.exe "salida/$nombre" -Force

# Comprobación: ninguna ruta del equipo dentro del ejecutable.
$texto = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes("salida/$nombre"))
foreach ($ruta in @($env:USERPROFILE, $PSScriptRoot)) {
    if ($texto.Contains($ruta)) { throw "El ejecutable contiene la ruta $ruta" }
}

$hash = (Get-FileHash "salida/$nombre" -Algorithm SHA256).Hash.ToLower()
# SHA256SUMS.txt: se reemplaza solo la línea de este archivo (la de Linux, de publicar.sh, se conserva).
$sumas = "$PSScriptRoot/salida/SHA256SUMS.txt"
$otras = if (Test-Path $sumas) { @(Get-Content $sumas | Where-Object { $_ -and -not $_.EndsWith("  $nombre") }) } else { @() }
[IO.File]::WriteAllText($sumas, ((@($otras) + "$hash  $nombre") -join "`n") + "`n")
Write-Host "Listo: salida\$nombre" -ForegroundColor Green
Write-Host "SHA-256: $hash"
