#!/bin/sh
# Compila la versión de Linux para publicar en GitHub Releases:
#   salida/Encuadre-<versión>-linux-x64.tar.gz  (y su línea en salida/SHA256SUMS.txt)
#
# Uso (desde la raíz del proyecto, en Linux o WSL):  ./publicar.sh
#  - Pasa las pruebas, clippy y el formato antes de compilar.
#  - Quita del ejecutable las rutas del equipo de quien compila (--remap-path-prefix).
#  - El paquete lleva el ejecutable, instalar.sh, el acceso al menú y el icono.
set -eu
cd "$(dirname "$0")"

version=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
destino="${CARGO_TARGET_DIR:-target}/publicar-linux"
echo "Encuadre $version (Linux)"

cargo fmt --check || { echo "Formato: ejecuta cargo fmt"; exit 1; }
cargo clippy --all-targets -- -D warnings
cargo test

RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=${RUSTUP_HOME:-$HOME/.rustup}=/rustup --remap-path-prefix=$(pwd)=/encuadre" \
    cargo build --release --target-dir "$destino"

# Comprobación: ninguna ruta del equipo dentro del ejecutable.
for ruta in "$HOME" "$(pwd)"; do
    if grep -qaF "$ruta" "$destino/release/encuadre"; then
        echo "El ejecutable contiene la ruta $ruta"
        exit 1
    fi
done

nombre="Encuadre-$version-linux-x64"
tmp=$(mktemp -d)
mkdir "$tmp/$nombre"
install -m 755 "$destino/release/encuadre" "$tmp/$nombre/encuadre"
install -m 755 recursos/linux/instalar.sh "$tmp/$nombre/instalar.sh"
install -m 644 recursos/linux/encuadre.desktop recursos/linux/encuadre.png LICENSE "$tmp/$nombre/"
mkdir -p salida
tar -C "$tmp" --owner=0 --group=0 -czf "salida/$nombre.tar.gz" "$nombre"
rm -rf "$tmp"

# SHA256SUMS.txt: se reemplaza solo la línea de este archivo (la de Windows se conserva).
huella=$(sha256sum "salida/$nombre.tar.gz" | cut -d' ' -f1)
touch salida/SHA256SUMS.txt
grep -v "  $nombre.tar.gz\$" salida/SHA256SUMS.txt | tr -d '\r' >salida/SHA256SUMS.nuevo || true
echo "$huella  $nombre.tar.gz" >>salida/SHA256SUMS.nuevo
mv salida/SHA256SUMS.nuevo salida/SHA256SUMS.txt
echo "Listo: salida/$nombre.tar.gz"
echo "SHA-256: $huella"
