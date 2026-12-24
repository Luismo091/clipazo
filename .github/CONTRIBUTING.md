# Colaborar con Clipazo

Gracias por querer ayudar. No hace falta programar: un buen reporte o una prueba en otra tarjeta gráfica sirven mucho.

## Antes de empezar

- Busca si ya existe un [reporte parecido](https://github.com/Luismo091/clipazo/issues).
- Para un cambio grande, abre primero una idea y la conversamos.
- Clipazo tiene que ser liviano. Si un cambio toca la grabación, muestra cuánto gasta antes y después.

## Preparar el proyecto

Sigue los pasos de [Compilar](../README.md#compilar). Después:

| Para | Comando |
|---|---|
| Ver la interfaz en el navegador, con un motor simulado | `pnpm dev`, dentro de `interfaz/` |
| Compilar más rápido mientras desarrollas | `pnpm tauri build --no-bundle -- --profile rapido`, dentro de `interfaz/` |
| Probar el núcleo | `cargo test -p clipazo-nucleo` |
| Probarlo también con ffmpeg | `cargo test -p clipazo-nucleo -- --include-ignored` |
| Probar el motor (solo Windows) | `cargo test -p clipazo-motor --lib` |
| Medir el consumo | `cargo run --release -p clipazo-motor -- banco` |

Las muestras del navegador necesitan videos: `node herramientas/escenas.mjs` los dibuja. La dirección acepta
`?sinjuego`, `?vacio`, `?muchos` y `?claro` para ver otros estados.

## Enviar un cambio

1. Crea una rama desde `main`.
2. Haz un cambio por solicitud, con una prueba si corrige una falla.
3. Escribe el código y los textos en español, como el resto del proyecto.
4. Si cambias la interfaz, agrega una imagen. Usa los juegos inventados de la muestra, no imágenes de juegos reales.
5. Si agregas una dependencia, corre `node herramientas/creditos.mjs`.
6. Si cambia algo que la gente nota, anótalo en `CHANGELOG.md`.

Lo que envíes queda bajo la [licencia MIT](../LICENSE) del proyecto.

Para rehacer las imágenes del README: `node herramientas/escenas.mjs` y después `node herramientas/capturas.mjs`.
