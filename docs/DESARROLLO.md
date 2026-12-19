# Desarrollo

## Requisitos (una vez)

### Windows

```powershell
winget install --id Rustlang.Rustup --scope user
rustup default stable-x86_64-pc-windows-gnullvm
winget install --id MartinStorsjo.LLVM-MinGW.UCRT --scope user    # enlazador, dlltool y windres (~170 MB)
```

No hace falta Visual Studio. El toolchain `gnullvm` usa LLVM-MinGW. El toolchain `gnu` normal no sirve, porque
su `dlltool` necesita un ensamblador que no trae.

### Linux (o WSL)

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- --profile minimal -c clippy,rustfmt
sudo apt install build-essential        # el enlazador (Debian/Ubuntu; en Fedora: gcc)
```

No hacen falta las cabeceras de Wayland ni de X11: sus librerías se cargan al arrancar. Para ejecutarlo hace falta
un escritorio con `libxkbcommon` (y `libxkbcommon-x11` en X11), algo que ya traen GNOME, KDE y los demás.

En WSL conviene compilar en el disco de Linux, que es mucho más rápido:
`CARGO_TARGET_DIR=~/encuadre-target cargo test`.

## Compilar y probar

```sh
cargo run                    # depurar
cargo build --release        # target/release/encuadre(.exe); en Windows, con icono, versión y manifiesto
cargo test                   # pruebas automáticas
cargo test -- --ignored      # además, la prueba contra el Google real (necesita internet)
cargo clippy --all-targets -- -D warnings
cargo fmt
```

Para tener Google Drive, el ejecutable necesita el registro de la aplicación en Google; ver
[GOOGLE-DRIVE.md](GOOGLE-DRIVE.md).

## Publicar una versión

```powershell
.\publicar.ps1             # Windows: salida\Encuadre-<versión>-instalador-windows-x64.exe y -portable-windows-x64.exe
.\instalador\probar.ps1    # prueba el instalador: actualizar, arranque con Windows, cerrar la versión abierta, desinstalar
```

El instalador (`instalador/encuadre.iss`) necesita Inno Setup 6 (`winget install --id JRSoftware.InnoSetup --scope
user`). Usa el mismo AppId que el instalador de la versión antigua en C#, así que la sustituye al actualizar. Antes de
copiar, cierra Encuadre: primero se lo pide con `encuadre --salir` y, si sigue abierto (versiones anteriores a la
0.1.2), lo cierra a la fuerza. El arranque con Windows ejecuta `encuadre --inicio`, que no muestra el aviso de
bienvenida. `probar.ps1` usa una variante aislada (`/DPRUEBA`: otro AppId, otra carpeta) y no toca una instalación
real ni las copias abiertas.

```sh
./publicar.sh      # Linux o WSL: salida/Encuadre-<versión>-linux-x64.tar.gz (ejecutable, instalar.sh, icono, .desktop)
```

Los dos pasan antes las pruebas, clippy y el formato, quitan del ejecutable las rutas del equipo de quien compila
(que Rust guarda para los mensajes de error) y comprueban que no quede ninguna. Cada uno añade su línea a
`salida/SHA256SUMS.txt` sin borrar la del otro. Después: `git tag v<versión>`, `git push --tags` y crear la
versión en GitHub Releases subiendo los archivos de `salida/`.

GitHub Actions (`.github/workflows/compilar.yml`) hace lo mismo en cada cambio: Windows con el mismo toolchain
(gnullvm + LLVM-MinGW, con versión y huella fijas) y Linux en Ubuntu 22.04. Los paquetes quedan como artefactos de
cada ejecución.

### Firma del ejecutable de Windows

Sin firma, Windows SmartScreen muestra «Editor desconocido» y avisa al ejecutarlo. Encuadre pide la firma gratuita
de la [SignPath Foundation](https://signpath.org) para proyectos de código abierto, que firma solo lo compilado en
GitHub Actions y exige aprobar a mano cada versión. Cuando SignPath acepte el proyecto:

1. En SignPath, crea el proyecto `encuadre` con la política de firma `release-signing` y GitHub Actions como
   sistema de compilación de confianza.
2. En GitHub → Settings → Secrets and variables → Actions: la variable `SIGNPATH_ORGANIZATION_ID` y el secreto
   `SIGNPATH_API_TOKEN`.
3. Al subir una etiqueta `v*`, el trabajo `firmar-windows` envía los `.exe` a SignPath, espera la aprobación y deja
   los ejecutables firmados en el artefacto `encuadre-windows-firmado`, que son los que se publican.
4. Pendiente entonces: firmar `encuadre.exe` **antes** de empaquetarlo en el instalador (Inno Setup admite
   `SignTool=`), para que también vaya firmado el programa instalado y no solo el instalador.

Aun firmado, SmartScreen puede avisar en las primeras versiones hasta que el editor gana reputación.

En local, el paquete de Linux puede compilarse en una distribución más nueva (p. ej. Ubuntu 24.04): solo exige glibc 2.35 (las referencias a 2.39 son débiles).
Compruébalo con `objdump -p target/release/encuadre | grep GLIBC` si cambias de sistema de compilación.

Variables de entorno útiles:

| Variable | Para qué |
|---|---|
| `ENCUADRE_CAPTURAS_UI=C:\carpeta` | Las pruebas guardan ahí las imágenes que pinta la superposición, para revisarlas |
| `ENCUADRE_PRESENTACION=C:\carpeta` | Regenera las imágenes del README (`docs/img`) sobre una pantalla de ejemplo con datos ficticios |
| `ENCUADRE_RS_DATOS=C:\carpeta` | Cambia la carpeta de datos (por defecto `%APPDATA%\EncuadreRs` o `~/.local/share/encuadre`). Las pruebas siempre usan una temporal |

## Estructura

El núcleo es común y no sabe nada del sistema: recibe el ratón y el teclado y devuelve una imagen ya dibujada.
Cada sistema solo pone la captura, la ventana que copia esa imagen a la pantalla, el portapapeles y los diálogos.

```
build.rs              Windows: cliente OAuth al ejecutable + icono, versión y manifiesto (windres)
recursos/             encuadre.ico y encuadre.manifest; linux/: instalar.sh, encuadre.desktop y el icono
src/main.rs           Elige el arranque de cada sistema

Núcleo común
src/superposicion.rs  Pantalla congelada: selección (mover y redimensionar), herramientas, barras, paleta e historial,
                      y su dibujo completo en memoria (componer). Sus pruebas, en src/superposicion/pruebas.rs.
                      Capas: captura con censuras + anotaciones = vista. Solo se recomponen las zonas que cambian
src/anotaciones.rs    Lápiz, marcador, línea, flecha, rectángulo, texto y pasos: modelo y dibujo suavizado, leyenda
src/cuadro_pasos.rs   Cuadro «Textos de los pasos» dibujado sobre la captura (Linux)
src/fuente/           Textos a máscaras de opacidad: GDI en Windows, fuente del sistema con ttf-parser en Linux
src/iconos.rs         Iconos de las barras, dibujados con las mismas primitivas (nítidos a cualquier escala)
src/imagen.rs         Imagen BGRA: recortar, pegar, pixelar, PNG y DIB para el portapapeles
src/geometria.rs      Rectángulos, zonas para redimensionar, restricciones con Mayús y colocación de barras
src/rutas.rs          Carpetas (Imágenes de cada sistema), nombres con fecha y registro local (registro.log)
src/teclas.rs         Códigos de las teclas que entiende la superposición

Windows (src/win/)
mod.rs                Instancia única (mutex + evento) y arranque
app.rs                Bandeja, menú, teclas globales, avisos y qué hacer con cada captura
opciones.rs           Opciones (teclas, carpeta) en opciones.txt, importación de la versión en C# y arranque con Windows
ventana_opciones.rs   Ventana «Opciones de Encuadre» (cuenta de Google, recuadros de teclas, carpeta)
ventana.rs            Ventana de la superposición: ratón, teclado y copia de la imagen a la pantalla
captura.rs            BitBlt de todos los monitores y lista de monitores
dialogos.rs           Selector de color, Guardar como e imprimir (diálogos de Windows)
pasos.rs              Cuadro «Textos de los pasos» (controles nativos, cambios en vivo)
portapapeles.rs       Imagen (CF_DIB + «PNG») y texto
texto.rs              Cadenas UTF-16
src/nube/             Google: OAuth (PKCE + receptor local), Drive v3, cola de pendientes, enlaces,
                      WinHTTP (HTTPS), DPAPI y BCrypt, JSON y codificaciones mínimas

Linux (src/linux/)
mod.rs                Arranque (una captura por ejecución), qué hacer con cada captura y opciones de la línea de órdenes
ventana.rs            Una ventana a pantalla completa por monitor (winit + softbuffer), ratón y teclado
portal.rs             Portal de escritorio por D-Bus: captura de pantalla y «Guardar como»
captura.rs            Captura por el portal (Wayland y X11) o, si no hay portal, directa de X11
portapapeles.rs       Imagen y texto (arboard); un proceso en segundo plano sirve la imagen copiada
aviso.rs              Avisos del escritorio (org.freedesktop.Notifications)
```

## Decisiones

- **Pocas dependencias, versiones fijas.** En Windows solo dos (`windows = "=0.62.2"` y `png = "=0.18.1"`): el
  HTTPS, el cifrado y el SHA-256 los pone Windows, para que el `.exe` sea pequeño y fácil de auditar. En Linux,
  las imprescindibles para hablar con Wayland, X11 y el escritorio (`winit`, `softbuffer`, `zbus`, `arboard`,
  `x11rb`, `ttf-parser`, `ab_glyph_rasterizer` y `libc`), sin funciones que no se usan (por ejemplo, sin las
  decoraciones de ventana de `winit`).
- **El dibujo está en el núcleo, no en el sistema.** Las dos versiones pintan la misma imagen, que las pruebas
  comparan píxel a píxel. Componer una pantalla 4K entera tarda unos 4,5 ms.
- **Linux sin proceso residente.** Wayland no deja a las aplicaciones registrar atajos globales ni capturar la
  pantalla por su cuenta: el atajo lo crea el escritorio y la captura la da el portal. Por eso cada pulsación
  lanza `encuadre`, que captura y termina.
- **Dibujo propio con suavizado**: lo que se ve en pantalla es exactamente lo que se copia, y se puede probar
  píxel a píxel.
- **Sin telemetría**: no se añade ninguna conexión de red fuera de `src/nube/`, que solo se usa si el usuario
  inicia sesión con Google. Una contribución que añada telemetría, analíticas o comprobaciones de
  actualizaciones automáticas no se aceptará.
