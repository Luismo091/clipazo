# Clipazo

Grabador de clips de juegos para Windows, hecho en Rust. Mantiene los últimos
minutos ya comprimidos en la RAM y, cuando algo bueno pasa, los guarda sin recodificar.

> Versión inicial: la ventana y el motor ya están conectados; falta probarlos a fondo con juegos reales.

## Qué hace

- **Cinta en memoria:** nada se escribe al disco hasta que guardas un clip.
- **Clips automáticos:** aprende tu volumen normal de voz y guarda cuando gritas, te ríes o celebras.
- **Edits automáticos:** al cerrar el juego corta el tiempo muerto, pone cámara lenta en la mejor
  jugada, acerca la imagen en cada reacción y baja el juego cuando hablas.
- **Sonido en tres pistas:** mezcla, equipo y micrófono.
- **Perfiles por juego:** VALORANT, Fortnite y otros; agrega los tuyos en los ajustes.

No se engancha al juego ni lee su memoria: usa la captura de pantalla propia de Windows.

## Uso

Abre `clipazo.exe`. Al cerrar la ventana sigue grabando desde la bandeja de Windows, sin gastar
memoria en la interfaz. `F8` guarda los últimos 30 segundos y `F7` marca un momento.

Los clips quedan en `Videos\Clipazo` y los ajustes en `%APPDATA%\Clipazo\clipazo.toml`.
Los edits y la exportación necesitan [ffmpeg](https://ffmpeg.org); grabar no.

## Compilar

Hace falta Rust, Node, pnpm y las herramientas de C++ de Visual Studio.

```
cd interfaz
pnpm install
pnpm tauri build --no-bundle
```

El programa queda en `target/release/clipazo.exe`. `pnpm dev` abre la interfaz en el navegador
con un motor simulado. Para desarrollar, `pnpm tauri build --no-bundle -- --profile rapido` recompila antes. `cargo test -p clipazo-nucleo` corre las pruebas.

## Estructura

| Carpeta | Contenido |
|---|---|
| `nucleo/` | Cinta, MP4, detector de reacciones, plan de edición y biblioteca. Sin dependencias de Windows. |
| `motor/` | Captura, codificación en la tarjeta gráfica, sonido, atajos y edits. Incluye una versión de consola. |
| `interfaz/` | La ventana (Preact) y la aplicación (Tauri). |
| `diseno/` | Prototipo inicial. |

## Lo que sigue

- [ ] Probar y medir con VALORANT y Fortnite abiertos
- [ ] Aviso y panel rápido dentro del juego
- [ ] Separar el chat de voz del sonido del juego
- [ ] Detectar bajas en la imagen, además de la voz
- [ ] Límite de espacio en disco y clips fijados
