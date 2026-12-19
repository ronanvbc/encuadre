# Encuadre

**Español** · [English](README.en.md)

[![Licencia: GPL-3.0](https://img.shields.io/badge/licencia-GPL--3.0-blue.svg)](LICENSE)
![Windows 10 y 11](https://img.shields.io/badge/Windows-10%20%C2%B7%2011-0078d4)
![Linux: Wayland y X11](https://img.shields.io/badge/Linux-Wayland%20%C2%B7%20X11-f0c000)
![Hecho en Rust](https://img.shields.io/badge/hecho%20en-Rust-b7410e)
![Sin telemetría](https://img.shields.io/badge/telemetr%C3%ADa-ninguna-2ea44f)

**Capturas de pantalla para Windows y Linux: eliges el área, la anotas, tapas lo privado y la copias.**
Libre, muy ligero y **sin telemetría**. Una alternativa de código abierto a Lightshot.

![Encuadre: selección con flechas numeradas, resaltado y un dato censurado](docs/img/encuadre.png)

> [!IMPORTANT]
> **Encuadre no tiene telemetría.** No envía estadísticas, ni informes de errores, ni «comprobaciones de
> actualizaciones», ni identificadores del equipo. No muestra anuncios y no pide crear ninguna cuenta.
> Si no inicias sesión con Google, **no se conecta a internet en absoluto**. [Más detalles abajo](#privacidad-sin-telemetría).

## ¿Por qué Encuadre?

- **Tus capturas son tuyas.** Se quedan en tu equipo. Si las quieres en la nube, van a **tu propio Google Drive**,
  no al servidor de otra empresa. Nada se publica salvo que tú pulses «Compartir enlace».
- **Ligero de verdad.** En Windows es un único `.exe` de unos **700 KB** que usa unos **8 MB de memoria** mientras
  espera en la bandeja; en Linux, un único ejecutable de unos 5 MB que solo se abre cuando capturas. No hace falta
  instalar .NET, Java ni ningún otro runtime.
- **Igual en Windows y en Linux.** Las mismas herramientas, los mismos atajos y el mismo dibujo, píxel a píxel.
- **Hecho para explicar cosas.** Las **flechas numeradas** (1, 2, 3…) con un texto por paso sirven para
  tutoriales, soporte técnico y reportes de errores. Los textos se ven junto a cada número o en una leyenda.
- **Proteger datos en un clic.** Con **Censurar** pixelas contraseñas, correos o números de tarjeta antes de
  compartir. El pixelado se hace sobre la imagen, así que no queda nada «debajo» que se pueda recuperar.
- **Libre para siempre.** Licencia GPL-3.0: puedes usarlo, estudiarlo, modificarlo y compartirlo. Nadie puede
  convertirlo en una versión cerrada.

### Comparación con Lightshot

Solo se comparan hechos públicos y comprobables, con su fuente.

| | Lightshot | **Encuadre** |
|---|---|---|
| Código fuente | Cerrado | **Abierto (GPL-3.0)** |
| Telemetría y anuncios | Su web y su galería muestran anuncios y comparten datos recogidos automáticamente con anunciantes [¹](#fuentes) | **Ninguna.** Sin anuncios ni rastreo |
| Al compartir una captura | Se sube a `prnt.sc`, donde **toda imagen es pública** y «nunca está completamente oculta» [¹](#fuentes). Sus enlaces cortos se pueden adivinar [²](#fuentes) | Se sube a **tu Google Drive**. El enlace lleva un identificador largo y aleatorio, y puedes borrar el archivo o retirar el permiso cuando quieras |
| Cuenta necesaria | No | No (Google solo si quieres usar Drive) |
| Flechas numeradas con textos | No [³](#fuentes) | **Sí** |
| Censurar (pixelar) | No [³](#fuentes) | **Sí** |

## Qué puedes hacer

Pulsa **Impr Pant** y arrastra para elegir el área. Después puedes moverla o cambiarle el tamaño desde los
bordes, y **Ctrl+A** elige la pantalla entera.

- **Dibujar:** lápiz, línea, flecha, rectángulo, **marcador** (resalta sin tapar el texto) y texto. Con **Mayús**,
  las líneas van a 45° y los rectángulos salen cuadrados.
- **Explicar:** flechas numeradas con su texto, que puedes mover y editar.
- **Proteger:** censurar (pixelar) cualquier zona.
- **Personalizar:** 10 colores (o cualquiera con «Más colores…») y 3 grosores. La rueda del ratón también
  cambia el grosor.
- **Corregir:** deshacer y rehacer todo (Ctrl+Z / Ctrl+Y).
- **Terminar:** copiar (Ctrl+C o doble clic), guardar (Ctrl+S), guardar como (Ctrl+Mayús+S), imprimir (Ctrl+P,
  en Windows) o compartir un enlace de Drive (Ctrl+D, en Windows).

Al pasar el ratón por cada botón se ve su nombre y su atajo. La lista completa está en [docs/USO.md](docs/USO.md).

| Lo que se copia (textos junto a cada número) | Con la opción «leyenda» |
|---|---|
| ![Imagen final con pasos numerados](docs/img/resultado.png) | ![Imagen final con los textos en una leyenda](docs/img/leyenda.png) |

## Privacidad: sin telemetría

Encuadre no «llama a casa». Puedes comprobarlo en el código:

- **Sin Google Drive** (por defecto): no hace **ninguna** conexión de red.
- **Con Google Drive** (si inicias sesión): solo habla con los servidores de Google (`accounts.google.com`,
  `oauth2.googleapis.com` y `www.googleapis.com`) para iniciar sesión y subir **las capturas que tú copias,
  guardas o compartes**. Todo el código de red está en [`src/nube/`](src/nube).
- Pide el permiso mínimo de Drive (`drive.file`), con el que **solo ve los archivos que él mismo crea**, no el
  resto de tu Drive.
- Tu contraseña de Google nunca pasa por Encuadre: inicias sesión en tu navegador. El permiso se guarda
  **cifrado** para tu usuario de Windows (DPAPI), y «Cerrar sesión de Google» lo borra y lo revoca.
- **En Linux** no hace ninguna conexión de red (Drive aún no está disponible ahí). Solo habla, dentro de tu equipo
  y por D-Bus, con tu escritorio: para pedirle la captura, el diálogo «Guardar como» y los avisos.
- Lo que guarda en tu equipo: tus capturas (en `Imágenes/Encuadre`) y un registro local (`registro.log`) que
  **no se envía a ningún sitio**, en `%APPDATA%\EncuadreRs` (Windows) o `~/.local/share/encuadre` (Linux).

Una prueba sencilla: bloquea `encuadre.exe` en el Firewall de Windows. Todo seguirá funcionando menos Drive.

## Descargar y usar

### Windows

1. Descarga **`Encuadre-<versión>-instalador-windows-x64.exe`** de la
   [última versión](https://github.com/ronanvbc/encuadre/releases/latest) (Windows 10 o 11 de 64 bits).
2. Ejecútalo. No pide permisos de administrador. Al terminar, Encuadre se abre: aparece un icono en la bandeja y ya
   puedes pulsar **Impr Pant**.
3. Arranca solo cada vez que enciendes el equipo (puedes desmarcarlo durante la instalación). Lo encuentras en el
   menú Inicio y se desinstala desde **Configuración → Aplicaciones**.

**Para actualizar**, descarga el instalador de la versión nueva y ejecútalo: cierra Encuadre si está abierto,
sustituye la versión anterior (también la antigua 0.2.0, hecha en C#) y conserva tus opciones. Encuadre no busca
actualizaciones por su cuenta, porque eso sería conectarse a internet sin que lo pidas.

¿Prefieres no instalar nada? Descarga **`Encuadre-<versión>-portable-windows-x64.exe`**: se ejecuta tal cual, desde
cualquier carpeta, pero no arranca con Windows ni aparece en el menú Inicio.

> [!NOTE]
> **¿Por qué Windows dice que «no es seguro»?** El ejecutable aún no lleva firma digital, y Windows SmartScreen
> avisa de todo programa sin firma que todavía han descargado pocas personas («Editor desconocido»). No significa
> que tenga un virus. Pulsa **Más información → Ejecutar de todas formas**. Estamos tramitando una firma gratuita
> para proyectos de código abierto.
>
> Para comprobar que el archivo es exactamente el publicado, compara su huella con la de `SHA256SUMS.txt` de la
> misma versión: `Get-FileHash .\Encuadre-0.1.3-instalador-windows-x64.exe` en PowerShell. Cada versión se compila también
> en [GitHub Actions](https://github.com/ronanvbc/encuadre/actions), a la vista de todos. O compílalo tú desde el
> código ([docs/DESARROLLO.md](docs/DESARROLLO.md)).

**Opciones** (clic derecho en el icono → **Opciones…**): tu cuenta de Google, las teclas (**Impr Pant** para
capturar un área y **Mayús+Impr Pant** para guardar la pantalla entera), la carpeta de las capturas y si Encuadre
arranca al encender el equipo. Si actualizas desde la antigua 0.2.0, se conservan tus teclas y tu carpeta.

**Google Drive:** en Opciones, **Iniciar sesión con Google…**, eliges tu cuenta en el navegador y listo. Desde
entonces cada captura que copies o guardes queda también en tu Drive (carpeta «Encuadre»), y **Compartir enlace**
(Ctrl+D) copia un enlace para enviarla a quien quieras. Encuadre solo ve los archivos que él mismo crea en tu Drive.
Más detalles: [docs/GOOGLE-DRIVE.md](docs/GOOGLE-DRIVE.md).

### Linux

Funciona en Wayland y en X11 (GNOME, KDE Plasma y otros), en distribuciones de 64 bits con glibc 2.35 o posterior:
Ubuntu 22.04, Debian 12, Fedora 36, Linux Mint 21 o más nuevas.

```sh
tar xzf Encuadre-<versión>-linux-x64.tar.gz
cd Encuadre-<versión>-linux-x64
./instalar.sh
```

No necesita `sudo`: se instala solo para tu usuario (en `~/.local`) y aparece en el menú de aplicaciones. En GNOME,
`instalar.sh` crea además el atajo de teclado y te pregunta si quieres usar **Impr Pant** (la captura de GNOME
pasa entonces a Mayús+Impr Pant). En otros escritorios, crea un atajo con el comando `~/.local/bin/encuadre`.
Para desinstalarlo: `./instalar.sh --quitar`.

Diferencias con Windows:

- No se queda en segundo plano: el atajo abre Encuadre, capturas y se cierra. Por eso no hay icono en la bandeja.
- La captura se pide al escritorio (el «portal», como hacen las apps de GNOME y KDE). La primera vez, el
  escritorio puede preguntarte si Encuadre puede hacer capturas.
- Aún no están **Imprimir**, **Más colores…** ni Google Drive: no se muestran en vez de fallar.

## Cómo está hecho

Está escrito en Rust, sin ningún framework de interfaz. Todo lo que ves (la selección, las barras, las anotaciones y
el cuadro de los pasos) se dibuja con suavizado en Rust puro, igual en los dos sistemas. Así, lo que ves en
pantalla es exactamente la imagen que se copia, y se prueba píxel a píxel (más de 90 pruebas automáticas).

- **Windows:** la API nativa ([`windows-rs`](https://github.com/microsoft/windows-rs)) y `png`. El HTTPS, el cifrado
  y el SHA-256 los pone Windows.
- **Linux:** `winit` y `softbuffer` para las ventanas (Wayland y X11), `zbus` para hablar con el escritorio,
  `arboard` para el portapapeles y `ttf-parser` para usar la fuente del sistema.

| Documento | Contenido |
|---|---|
| [docs/USO.md](docs/USO.md) | Todas las herramientas, acciones y atajos |
| [docs/DESARROLLO.md](docs/DESARROLLO.md) | Compilar, probar y estructura del código |
| [docs/GOOGLE-DRIVE.md](docs/GOOGLE-DRIVE.md) | Cómo funciona Drive y cómo registrar la aplicación en Google |

## Próximamente

- La interfaz también en inglés.
- En Linux: imprimir, Google Drive y un paquete Flatpak.
- Detectar y censurar automáticamente correos y números de tarjeta.

## Contribuir y seguridad

Las ideas y los errores son bienvenidos en [Issues](https://github.com/ronanvbc/encuadre/issues). Para contribuir con código, lee
[CONTRIBUTING.md](CONTRIBUTING.md). Si encuentras un problema de seguridad, avísalo en privado como se
explica en [SECURITY.md](SECURITY.md).

Si Encuadre te resulta útil, **dale una estrella ⭐**: es la forma de saber que se usa, porque no hay
telemetría.

## Licencia

Copyright (c) 2026 Ronald Rodriguez O.

Encuadre es software libre: puedes redistribuirlo y modificarlo según los términos de la
[GNU General Public License v3.0](LICENSE) o, si lo prefieres, de cualquier versión posterior publicada por la
Free Software Foundation. Se distribuye con la esperanza de que sea útil, pero **sin ninguna garantía**.

### Fuentes

1. Política de privacidad de Lightshot (Skillbrains), consultada en diciembre de 2026:
   <https://app.prntscr.com/privacy.html>. Cita literal: «every image uploaded … is public … No image uploaded
   to this website is ever completely hidden from public view». También dice que proporciona datos recogidos
   automáticamente a «third party advertisers».
2. WIRED, «The Lightshot screenshot app is a privacy nightmare» (9 de febrero de 2021):
   <https://www.wired.com/story/lightshot-chrome-screenshot-app>.
3. Comparativa de Sleekshot, «Best Screenshot Tool for Windows 11 & 10» (2026), tabla «Which features each tool
   has», que dice de Lightshot «Blur / pixelate: No» y «Step numbers: No»:
   <https://sleekshot.app/en/blog/best-screenshot-apps-windows>. La web oficial de Lightshot no menciona
   ninguna de las dos herramientas.

*Lightshot es una marca de sus respectivos dueños. Encuadre no tiene relación con ellos.*
