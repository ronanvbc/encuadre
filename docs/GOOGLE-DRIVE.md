# Google Drive

## Qué hace

Para usarlo: clic derecho en el icono de la bandeja → **Opciones…** → **Iniciar sesión con Google…** (también está
en el mismo menú). Se abre el navegador, eliges tu cuenta y aceptas. A partir de ahí:

- Cada captura que **copies o guardes** se guarda también en tu Drive, en la carpeta «Encuadre».
- **Compartir enlace** (Ctrl+D) sube la captura, permite verla a quien tenga el enlace y lo copia al
  portapapeles.

## Lo que pasa por dentro

- Encuadre nunca ve tu contraseña. El inicio de sesión ocurre en tu navegador, en la página de Google (OAuth
  con PKCE y redirección a `127.0.0.1`).
- Solo pide el permiso `drive.file`, con el que **ve únicamente los archivos que él mismo crea**, no el resto de
  tu Drive.
- Cada captura se escribe primero en `%APPDATA%\EncuadreRs\pendientes-drive` y se borra cuando Drive confirma la
  subida. Sin internet, se reintenta cada 5 minutos y al arrancar, así que no se pierde ninguna.
- El permiso se guarda cifrado para tu usuario de Windows (DPAPI). **Cerrar sesión de Google** lo borra y lo
  revoca en Google.
- Un enlace compartido da permiso de **solo lectura** a «cualquiera con el enlace». El identificador del
  archivo es largo y aleatorio, así que no se puede adivinar. Para dejar de compartir, borra el archivo en Drive
  o quita el permiso desde Drive.
- Servidores con los que se comunica: `accounts.google.com`, `oauth2.googleapis.com` y `www.googleapis.com`.
  Ninguno más. El código está en [`src/nube/`](../src/nube).

## Registrar Encuadre en Google (solo quien compila, una vez)

Para que quien lo use solo tenga que «iniciar sesión», Google exige que la aplicación esté registrada, como
cualquier app que se conecta a Google. El registro lo hace **una sola vez quien compila Encuadre**: queda dentro
del `.exe`, y quien lo instala no tiene que configurar nada.

1. Entra en [Google Cloud Console](https://console.cloud.google.com/) y crea un proyecto llamado «Encuadre».
2. **APIs y servicios → Biblioteca** → **Google Drive API** → **Habilitar**.
3. **Google Auth Platform → Branding**: pon el nombre «Encuadre» y los correos de asistencia y de contacto. El
   logotipo puede quedar vacío.
4. **Público**: elige el tipo **Externo** y pulsa **Publicar app** (en producción). Así el permiso no caduca a
   los 7 días y puede usarlo cualquier cuenta. `drive.file` es un permiso «no sensible», por lo que Google no
   exige revisión para publicar.
5. **Clientes → Crear cliente** → tipo **App de escritorio** → **Descargar JSON**.
6. Guarda ese archivo como `google-cliente.json` en la raíz del proyecto, junto a `Cargo.toml`. Está en
   `.gitignore`, así que no se sube al repositorio.
7. Vuelve a compilar con `cargo build --release`.

También se pueden usar las variables de entorno `ENCUADRE_GOOGLE_ID` y `ENCUADRE_GOOGLE_SECRETO`. Las versiones
publicadas se compilan en GitHub Actions con los secretos del repositorio del mismo nombre (**Settings → Secrets and
variables → Actions**); sin ellos, el ejecutable sale sin Google Drive.

Sin ese archivo, Encuadre compila igual (con un aviso), y el menú explica que falta el registro.

En las aplicaciones de escritorio, Google no considera secreto el «client secret», porque viaja dentro del
programa. La protección está en PKCE y en que cada usuario acepta en su propio navegador.
