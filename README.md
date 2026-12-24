# Clipazo

Grabador de clips de juegos para Windows, hecho en Rust. Mantiene los últimos
minutos ya comprimidos en la RAM y, cuando algo bueno pasa, los guarda sin recodificar.

> Versión inicial. El motor funciona por consola; la interfaz está diseñada en `diseno/` y falta conectarla.

## Qué hace

- **Cinta en memoria:** nada se escribe al disco hasta que guardas un clip.
- **Clips automáticos:** aprende tu volumen normal de voz y guarda cuando gritas, te ríes o celebras.
- **Edits automáticos:** al cerrar el juego corta el tiempo muerto, pone cámara lenta en la mejor
  jugada, acerca la imagen en cada reacción y baja el juego cuando hablas.
- **Sonido en tres pistas:** mezcla, equipo y micrófono.
- **Perfiles por juego:** VALORANT, Fortnite y otros; agrega los tuyos en los ajustes.

No se engancha al juego ni lee su memoria: usa la captura de pantalla propia de Windows.

## Uso

```
clipazo                 espera un juego y lo graba
clipazo probar 10       graba la pantalla 10 segundos, sin micrófono
clipazo editar clip.mp4 crea el edit de un clip guardado
```

`F8` guarda los últimos 30 segundos y `F7` marca un momento. Los clips quedan en `Videos\Clipazo`.
La primera vez se crea `clipazo.toml` junto al programa, con todos los ajustes.
Los edits necesitan [ffmpeg](https://ffmpeg.org) instalado; grabar no.

## Estructura

| Carpeta | Contenido |
|---|---|
| `nucleo/` | Cinta, MP4, detector de reacciones y plan de edición. Sin dependencias de Windows. |
| `motor/` | Captura, codificación en la tarjeta gráfica, sonido, atajos y edits. |
| `diseno/` | Prototipo de la interfaz. |

Cada cambio se compila en GitHub Actions; el `.exe` queda en los archivos de cada ejecución.

## Lo que sigue

- [ ] Probar y medir con VALORANT y Fortnite abiertos
- [ ] Interfaz con Tauri a partir del prototipo
- [ ] Aviso y panel rápido dentro del juego
- [ ] Separar el chat de voz del sonido del juego
- [ ] Detectar bajas en la imagen, además de la voz
- [ ] Límite de espacio en disco y clips fijados
