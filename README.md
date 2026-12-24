# Clipazo

Grabador de clips de juegos para Windows, hecho en Rust. Mantiene los últimos
minutos ya comprimidos en la RAM y, cuando algo bueno pasa, los guarda sin recodificar.

> En desarrollo, probado con VALORANT en Windows 11 y una tarjeta NVIDIA.

## Qué hace

- **Cinta en memoria:** nada se escribe al disco hasta que guardas un clip.
- **Clips automáticos:** aprende tu volumen normal de voz y guarda cuando gritas, te ríes o celebras.
- **Edits automáticos:** al cerrar el juego corta el tiempo muerto, pone cámara lenta en la mejor
  jugada, acerca la imagen en cada reacción y baja el juego cuando hablas.
- **Sonido en tres pistas:** mezcla, equipo y micrófono. Funciona con audífonos 7.1 y no graba los avisos de Clipazo.
- **Aviso propio al guardar:** un golpe grave y dos notas, con volumen ajustable.
- **Perfiles por juego:** VALORANT, Fortnite y otros; agrega los tuyos en los ajustes.

No se engancha al juego ni lee su memoria: usa la captura de pantalla propia de Windows.

## Uso

Abre `clipazo.exe`. Al cerrar la ventana sigue grabando desde la bandeja de Windows, sin gastar
memoria en la interfaz. `F8` guarda los últimos 30 segundos y `F7` marca un momento.

Los clips quedan en `Videos\Clipazo` y los ajustes en `%APPDATA%\Clipazo\clipazo.toml`.
Los edits y la exportación necesitan [ffmpeg](https://ffmpeg.org); grabar no.

En el editor: `espacio` reproduce, `←` `→` saltan 5 s (con `Shift`, 1 s), `,` `.` avanzan un cuadro,
`I` y `O` marcan inicio y final, `Supr` elimina y `Esc` vuelve.

## Cuánto gasta

Medido a 1080p, 120 fps y 30 Mbps con una cinta de 2 minutos, en un portátil con RTX 4050:

| | |
|---|---|
| Procesador | cerca de 0,8 % del total |
| RAM del motor | cerca de 590 MB, de los que 440 son la cinta |
| Ventana tapada por el juego | 0 % de procesador |
| Ventana cerrada, sin grabar | menos de 10 MB |

`clipazo-consola medir` hace la misma medición en tu equipo sin guardar nada. La duración de la cinta
y los Mbps deciden casi toda la RAM.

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

- [ ] Probar con Fortnite
- [ ] Aviso y panel rápido dentro del juego
- [ ] Separar el chat de voz del sonido del juego
- [ ] Detectar bajas en la imagen, además de la voz
- [ ] Límite de espacio en disco y clips fijados
