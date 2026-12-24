# Clipazo

Grabador de clips de juegos para Windows, hecho en Rust. Mantiene los últimos
minutos ya comprimidos en la RAM y, cuando algo bueno pasa, los guarda sin recodificar.

> En desarrollo, probado con VALORANT en Windows 11 con gráficas NVIDIA y AMD.

## Qué hace

- **Cinta en memoria:** nada se escribe al disco hasta que guardas un clip.
- **Detecta tus juegos solo:** los de Steam, Epic, Riot y Xbox, y los que Windows ya reconoce. Los lanzadores no cuentan.
- **Clips automáticos:** aprende tu volumen y tu tono normales de voz y guarda cuando gritas, te ríes o celebras.
- **Línea de reacciones:** cada clip muestra dónde sonó el juego, dónde hablaste y qué sentiste: 😱 grito, 😂 risa,
  🥳 felicidad o 🤯 sorpresa. Lo reconoce por el sonido de tu voz, en tu equipo; si se equivoca, toca el emoji y cámbialo.
- **Compartir rápido:** copia el clip al portapapeles, lo deja liviano para Discord o lo pasa a vertical sin abrir el editor.
- **Marca de agua (opcional):** tu nick y el logo en la esquina que elijas al exportar, en Discord, en vertical y en los edits.
  Copiar siempre entrega el original.
- **Hasta 4K y 240 fps**, según lo que aguanten tu pantalla y tu tarjeta gráfica.
- **Edits automáticos (opcional):** corta el tiempo muerto, frena poco a poco en la mejor jugada, acerca la imagen de golpe
  con un grito y la hace rebotar con una risa, y baja el juego cuando hablas. Si quieres, pone el emoji de cada reacción
  sobre el video.
- **Sonido en tres pistas:** mezcla, equipo y micrófono. Funciona con audífonos 7.1 y no graba los avisos de Clipazo.
- **Aviso dentro del juego:** un letrero arriba confirma que el clip ya está en el disco, con el logo y el color del juego.
  Solo existe esos dos segundos, no recibe clics y no sale en tus clips. También suena un golpe grave y dos notas.
- **Eliges quién comprime:** cualquiera de tus gráficas o el procesador, en Ajustes, Avanzado. En automático usa la que
  dibuja tu pantalla y pasa a otra si no alcanza.

No se engancha al juego ni lee su memoria: usa la captura de pantalla propia de Windows, y el aviso es una ventana
normal encima. Por eso no puede verse si el juego está en pantalla completa exclusiva.

## Uso

Abre `clipazo.exe`. Al cerrar la ventana sigue grabando desde la bandeja de Windows, sin gastar
memoria en la interfaz. `F8` guarda los últimos 30 segundos y `F7` marca un momento.

Los clips quedan en `Videos\Clipazo` y los ajustes en `%APPDATA%\Clipazo\clipazo.toml`.
Los edits y la exportación necesitan [ffmpeg](https://ffmpeg.org); grabar no.

En el editor: `espacio` reproduce, `←` `→` saltan 5 s (con `Shift`, 1 s), `↑` `↓` van de una reacción a otra,
`,` `.` avanzan un cuadro, `I` y `O` marcan inicio y final, `Supr` elimina y `Esc` vuelve.

## Cuánto gasta

Medido a 1080p, 120 fps y 30 Mbps con una cinta de 2 minutos, en un portátil con RTX 4050:

| | |
|---|---|
| Procesador | cerca de 0,8 % del total |
| RAM del motor | cerca de 590 MB, de los que 440 son la cinta |
| Ventana tapada por el juego | 0 % de procesador |
| Ventana cerrada, sin grabar | menos de 10 MB |

Lo que comprime cada opción de ese portátil a 1080p, y lo que gasta el motor capturando la pantalla a 120 fps:

| | Llega a | Procesador |
|---|---|---|
| NVIDIA RTX 4050 | 578 fps | 0,3 % |
| AMD Radeon integrada | 164 fps | 0,5 % |
| Procesador | 313 fps | 12,6 % |

Ajustes, Avanzado, Comparar hace esta medición en tu equipo. Cada aviso dentro del juego cuesta unos 30 ms de un solo núcleo.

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

## Créditos y licencias

Clipazo usa Rust, [Tauri](https://tauri.app), [Preact](https://preactjs.com),
[windows-rs](https://github.com/microsoft/windows-rs) y la tipografía
[Bai Jamjuree](https://github.com/cadsondemak/Bai-Jamjuree) (SIL Open Font License 1.1), entre otros.
La lista completa está en [`creditos.json`](interfaz/src/creditos.json) y los textos de cada licencia en
[`licencias.txt`](interfaz/src/licencias.txt); en la aplicación aparecen en Ajustes, Créditos.
`node herramientas/creditos.mjs` los vuelve a generar cuando cambian las dependencias.

El logo de cada juego se lee del juego instalado y queda en `%APPDATA%\Clipazo\juegos`: el repositorio no trae ninguno.

FFmpeg es un programa aparte que instala cada persona: Clipazo no lo incluye.

Clipazo no está afiliado a Riot Games, Epic Games, Discord ni a ningún otro juego o servicio que menciona.
Sus nombres y marcas son de sus dueños.

## Lo que sigue

- [ ] Probar con Fortnite
- [ ] Panel rápido dentro del juego
- [ ] Separar el chat de voz del sonido del juego
- [ ] Detectar bajas en la imagen, además de la voz
- [ ] Límite de espacio en disco y clips fijados
