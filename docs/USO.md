# Uso de Encuadre

1. **Windows:** instálalo con `Encuadre-<versión>-instalador-windows-x64.exe` (o abre la versión portable). Aparece
   un icono en la bandeja y un aviso de bienvenida; después arranca solo al encender el equipo, sin aviso.
   **Linux:** instálalo con `instalar.sh` (ver el [README](../README.md#linux)).
2. Pulsa **Impr Pant** (en Windows también puedes hacer clic en el icono). La pantalla se congela y se oscurece.
3. **Arrastra** para elegir el área. Luego puedes **moverla** (arrastrando desde dentro, sin herramienta) o
   **cambiarle el tamaño** desde los bordes y las esquinas. **Ctrl+A** elige la pantalla entera.

Aparecen dos barras. Al pasar el ratón por un botón se ve su nombre y su atajo.

## Herramientas

Están en la barra vertical, a un lado de la selección. La herramienta activa se ve en azul, y pulsarla otra vez
la suelta.

| Botón | Atajo | Qué hace |
|---|---|---|
| Lápiz | L | Dibujo a mano alzada |
| Línea | I | Línea recta (con **Mayús**, ángulos de 45°) |
| Flecha | F | Flecha que señala donde sueltas (con Mayús, 45°) |
| Rectángulo | R | Marco (con Mayús, cuadrado) |
| Marcador | M | **Resalta** sin tapar el texto, como un fluorescente. Es amarillo por defecto y tiene su propio color |
| Texto | T | Clic donde quieras escribir. Mayús+Enter añade una línea, Enter o un clic fuera terminan y Ctrl+V pega. Con la herramienta activa, un clic sobre un texto lo edita |
| Numerada | N | Flechas numeradas con texto (ver abajo) |
| Censurar | P | Pixela lo que arrastras. Es irreversible en la imagen final |
| Color | C | Paleta con 10 colores, 3 grosores (o tamaños de texto) y **Más colores…**, que abre el selector de Windows (aún no en Linux) |
| Deshacer / Rehacer | Ctrl+Z / Ctrl+Y (o Ctrl+Mayús+Z) | Todo se puede deshacer y rehacer |

La **rueda del ratón** cambia el grosor (o el tamaño del texto) y lo indica arriba.

## Acciones

Están en la barra horizontal, debajo de la selección.

| Botón | Atajo | Qué hace |
|---|---|---|
| Compartir enlace | Ctrl+D | Sube la captura a tu Google Drive y **copia un enlace** que puede abrir cualquiera que lo tenga. Solo en Windows |
| Imprimir | Ctrl+P | Solo en Windows, de momento. Abre el diálogo de impresión. La imagen se ajusta a la página y nunca se imprime más grande que en pantalla |
| Copiar | Ctrl+C, Enter o doble clic | Al portapapeles |
| Guardar | Ctrl+S | En `Imágenes/Encuadre`, con la fecha en el nombre. En Windows, al pulsar el aviso se abre la carpeta |
| Guardar como… | Ctrl+Mayús+S | Eliges la carpeta y el nombre |
| Cerrar | Esc | Cancela. El clic derecho suelta primero la herramienta, luego la selección y al final cierra |

## Flechas numeradas (pasos)

1. Con **Numerada** activa, cada arrastre crea un número con flecha: 1, 2, 3… El número va donde empiezas a
   arrastrar y la punta donde sueltas. Un clic sin arrastrar deja solo el número.
2. Al cambiar de herramienta, o al pulsar Copiar o Guardar, se abre el cuadro **Textos de los pasos**, con una
   fila por número (en Linux aparece sobre la captura; **Tab** cambia de campo).
   - Lo que escribes **aparece en la captura al momento**, en una etiqueta junto a cada número.
   - **Enter** pasa al campo siguiente y, en el último, acepta. **Esc** o **Cancelar** deja los textos como
     estaban.
   - Con la casilla **Mostrar los textos como leyenda**, los textos van a un recuadro en una esquina que no tape
     nada.
   - Si abriste el cuadro desde Copiar o Guardar, al aceptar se copia o se guarda.
3. Un **doble clic sobre un número** vuelve a abrir el cuadro en ese paso.
4. Si **arrastras un número**, se mueve junto con su flecha.
5. **Ctrl+Z** quita el último paso, y los demás conservan su numeración.

Las etiquetas cambian de lado solas para no salirse de la selección.

## Opciones (Windows)

Clic derecho en el icono de la bandeja → **Opciones…**:

- **Cuenta de Google:** inicia o cierra sesión. Con la sesión iniciada, cada captura que copias o guardas queda
  también en tu Google Drive.
- **Teclas:** haz clic en un recuadro y pulsa las teclas que quieras. Retroceso lo deja sin tecla.
  - **Capturar un área** (Impr Pant): abre la captura con selección.
  - **Guardar la pantalla entera** (Mayús+Impr Pant): guarda toda la pantalla en la carpeta, sin preguntar.
- **Dónde se guardan las capturas:** por defecto, Imágenes\Encuadre.
- **Iniciar Encuadre al encender el equipo.**

Si otra aplicación ya usa la tecla elegida, Encuadre avisa y te ofrece cambiarla. Con Impr Pant (la de fábrica)
prueba antes Ctrl+Impr Pant y Ctrl+Mayús+2. Al actualizar desde la antigua versión 0.2.0 se conservan tus teclas
y tu carpeta.

En Linux el atajo lo pone el escritorio (lo crea `instalar.sh`), así que no hay ventana de opciones.
