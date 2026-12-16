# Contribuir a Encuadre

¡Gracias por tu interés!

- **Errores e ideas:** abre un [Issue](https://github.com/ronanvbc/encuadre/issues) con lo que pasó, lo que esperabas y tu sistema (versión de Windows,
  o distribución y escritorio de Linux, y si usas Wayland o X11). Si
  puedes, añade una captura, **censurando antes cualquier dato privado**.
- **Código:** abre un Pull Request pequeño y centrado en una sola cosa. Antes, comprueba que pasan:

    ```sh
  cargo fmt
  cargo clippy --all-targets -- -D warnings
  cargo test
  ```

## Reglas del proyecto

- **Sin telemetría.** No se aceptan analíticas, informes automáticos, comprobaciones de actualizaciones ni
  ninguna conexión de red nueva que el usuario no haya pedido expresamente.
- **Pocas dependencias.** Antes de añadir una crate, pregunta en un Issue. Las versiones van fijadas (`=x.y.z`).
- **Los dos sistemas.** La lógica y el dibujo van en el núcleo común; lo propio de cada sistema, en `src/win/` o
  `src/linux/`. Comprueba que compila en los dos (en Windows puedes usar WSL para Linux).
- El código, los comentarios y los textos de la interfaz están en español.
- La lógica nueva lleva pruebas. Si cambia algo visual, adjunta la imagen que generan las pruebas (ver
  [docs/DESARROLLO.md](docs/DESARROLLO.md)).

## Licencia de las contribuciones

Al enviar código aceptas que se publique bajo la misma licencia del proyecto,
[GPL-3.0 o posterior](LICENSE).
