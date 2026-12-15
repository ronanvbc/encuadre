# Desarrollo

## Requisitos (una vez)

```powershell
winget install --id Rustlang.Rustup --scope user
rustup default stable-x86_64-pc-windows-gnullvm
winget install --id MartinStorsjo.LLVM-MinGW.UCRT --scope user    # enlazador, dlltool y windres (~170 MB)
```

No hace falta Visual Studio. El toolchain `gnullvm` usa LLVM-MinGW. El toolchain `gnu` normal no sirve, porque
su `dlltool` necesita un ensamblador que no trae.

## Compilar y probar

```powershell
cargo run                    # depurar
cargo build --release        # target\release\encuadre.exe (con icono, versión y manifiesto)
cargo test                   # pruebas automáticas
cargo test -- --ignored      # además, la prueba contra el Google real (necesita internet)
cargo clippy --all-targets -- -D warnings
cargo fmt
```

Para tener Google Drive, el ejecutable necesita el registro de la aplicación en Google; ver
[GOOGLE-DRIVE.md](GOOGLE-DRIVE.md).

## Publicar una versión

```powershell
.\publicar.ps1     # pruebas + clippy + formato, y luego salida\Encuadre-<versión>-windows-x64.exe y SHA256SUMS.txt
```

El script quita del ejecutable las rutas del equipo de quien compila (que Rust guarda para los mensajes de
error) y comprueba que no quede ninguna. Después: `git tag v<versión>`, `git push --tags` y crear la versión en
GitHub Releases subiendo los dos archivos de `salida/`.

Variables de entorno útiles:

| Variable | Para qué |
|---|---|
| `ENCUADRE_CAPTURAS_UI=C:\carpeta` | Las pruebas guardan ahí las imágenes que pinta la superposición, para revisarlas |
| `ENCUADRE_PRESENTACION=C:\carpeta` | Regenera las imágenes del README (`docs/img`) sobre una pantalla de ejemplo con datos ficticios |
| `ENCUADRE_RS_DATOS=C:\carpeta` | Cambia la carpeta de datos (por defecto `%APPDATA%\EncuadreRs`). Las pruebas siempre usan una temporal |

## Estructura

```
build.rs              Cliente OAuth al ejecutable + icono, versión y manifiesto (windres)
recursos/             encuadre.ico y encuadre.manifest (PerMonitorV2, controles v6)
src/main.rs           Instancia única (mutex + evento) y arranque
src/app.rs            Bandeja, menú, atajo global, avisos y qué hacer con cada captura
src/superposicion.rs  Pantalla congelada: selección (mover y redimensionar), herramientas, barras, paleta e historial.
                      La lógica está separada de la ventana; sus pruebas, en src/superposicion/pruebas.rs.
                      Capas: captura con censuras + anotaciones = vista. Solo se recomponen las zonas que cambian
src/anotaciones.rs    Lápiz, marcador, línea, flecha, rectángulo, texto y pasos: modelo y dibujo suavizado
                      en Rust puro (+ textos con GDI), leyenda
src/iconos.rs         Iconos de las barras, dibujados con las mismas primitivas (nítidos a cualquier escala)
src/dialogos.rs       Selector de color, Guardar como e imprimir (diálogos de Windows)
src/pasos.rs          Cuadro «Textos de los pasos» (controles nativos, cambios en vivo)
src/captura.rs        BitBlt de todos los monitores y lista de monitores
src/imagen.rs         Imagen BGRA: recortar, pegar, pixelar, PNG y DIB para el portapapeles
src/portapapeles.rs   Imagen (CF_DIB + «PNG») y texto
src/geometria.rs      Rectángulos, zonas para redimensionar, restricciones con Mayús y colocación de barras
src/rutas.rs          Carpetas, nombres con fecha y registro local (registro.log)
src/texto.rs          Cadenas UTF-16 para Windows
src/nube/             Google: OAuth (PKCE + receptor local), Drive v3, cola de pendientes, enlaces,
                      WinHTTP (HTTPS), DPAPI y BCrypt, JSON y codificaciones mínimas
```

## Decisiones

- **Dos dependencias, versiones fijas** (`windows = "=0.62.2"` y `png = "=0.18.1"`). Todo lo demás (HTTPS,
  cifrado y SHA-256) lo pone Windows, para que el `.exe` sea pequeño y fácil de auditar.
- **Dibujo propio con suavizado**: lo que se ve en pantalla es exactamente lo que se copia, y se puede probar
  píxel a píxel.
- **Sin telemetría**: no se añade ninguna conexión de red fuera de `src/nube/`, que solo se usa si el usuario
  inicia sesión con Google. Una contribución que añada telemetría, analíticas o comprobaciones de
  actualizaciones automáticas no se aceptará.
