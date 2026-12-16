#!/bin/sh
# Instala Encuadre para tu usuario (sin sudo):
#   ~/.local/bin/encuadre, el acceso en el menú de aplicaciones y el icono.
# En GNOME, además, crea el atajo de teclado (Impr Pant, si quieres).
#
# Uso:  ./instalar.sh            instalar o actualizar
#       ./instalar.sh --quitar   desinstalar (no borra tus capturas)
set -eu

aqui=$(cd "$(dirname "$0")" && pwd)
bin="$HOME/.local/bin"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
iconos="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/256x256/apps"
ruta_atajo=/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/encuadre/
esquema=org.gnome.settings-daemon.plugins.media-keys
esquema_atajo="$esquema.custom-keybinding:$ruta_atajo"

# Devuelve Impr Pant a la captura de GNOME si se la había dado Encuadre.
devolver_impr_pant() {
    if [ "$(gsettings get org.gnome.shell.keybindings show-screenshot-ui 2>/dev/null)" = "['<Shift>Print']" ]; then
        gsettings reset org.gnome.shell.keybindings show-screenshot-ui 2>/dev/null || true
    fi
}

hay_gnome() {
    command -v gsettings >/dev/null 2>&1 &&
        gsettings list-keys "$esquema" 2>/dev/null | grep -q '^custom-keybindings$'
}

if [ "${1:-}" = "--quitar" ]; then
    rm -f "$bin/encuadre" "$apps/encuadre.desktop" "$iconos/encuadre.png"
    if hay_gnome; then
        actual=$(gsettings get "$esquema" custom-keybindings)
        nuevo=$(printf '%s' "$actual" | sed "s#, '$ruta_atajo'##; s#'$ruta_atajo', ##; s#'$ruta_atajo'##")
        case "$nuevo" in "[]") nuevo="@as []" ;; esac
        gsettings set "$esquema" custom-keybindings "$nuevo"
                for clave in name command binding; do
            gsettings reset "$esquema_atajo" "$clave" 2>/dev/null || true
        done
        devolver_impr_pant
    fi
    echo "Encuadre se ha quitado. Tus capturas siguen en su carpeta de Imágenes."
    exit 0
fi

mkdir -p "$bin" "$apps" "$iconos"
install -m 755 "$aqui/encuadre" "$bin/encuadre"
install -m 644 "$aqui/encuadre.png" "$iconos/encuadre.png"
sed "s#^Exec=encuadre#Exec=$bin/encuadre#" "$aqui/encuadre.desktop" >"$apps/encuadre.desktop"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$apps" 2>/dev/null || true
echo "Encuadre instalado en $bin/encuadre"

if ! hay_gnome; then
    echo
    echo "Falta el atajo de teclado: créalo en la configuración de tu escritorio con el comando"
    echo "  $bin/encuadre"
    echo "(en KDE: Preferencias del sistema → Atajos → Añadir orden)."
    exit 0
fi

# Atajo en GNOME
tecla='<Control>Print'
if [ -t 0 ]; then
    printf '¿Usar Impr Pant para Encuadre? (la captura de GNOME pasará a Mayús+Impr Pant) [S/n] '
    read -r respuesta || respuesta=s
    case "$respuesta" in
                [nN]*) devolver_impr_pant ;;
        *)
            tecla='Print'
            gsettings set org.gnome.shell.keybindings show-screenshot-ui "['<Shift>Print']" 2>/dev/null || true
            ;;
    esac
fi
actual=$(gsettings get "$esquema" custom-keybindings)
case "$actual" in
    *"$ruta_atajo"*) ;;
    "@as []" | "[]") gsettings set "$esquema" custom-keybindings "['$ruta_atajo']" ;;
    *) gsettings set "$esquema" custom-keybindings "${actual%]}, '$ruta_atajo']" ;;
esac
gsettings set "$esquema_atajo" name 'Encuadre'
gsettings set "$esquema_atajo" command "$bin/encuadre"
gsettings set "$esquema_atajo" binding "$tecla"
echo "Atajo creado: $tecla. Puedes cambiarlo en Configuración → Teclado → Atajos de teclado."
