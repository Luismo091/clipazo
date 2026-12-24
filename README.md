<div align="center">

<img src="interfaz/icono.svg" width="96" alt="Logo de Clipazo">

# Clipazo

**Guarda la jugada que acaba de pasar, sin gastar tu PC.**

Grabador de clips de juegos para Windows, hecho en Rust.<br>
Presionas una tecla y los últimos segundos quedan guardados.

[![Pruebas](https://github.com/Luismo091/clipazo/actions/workflows/compilar.yml/badge.svg)](https://github.com/Luismo091/clipazo/actions/workflows/compilar.yml)
![Versión 0.4.0](https://img.shields.io/badge/versi%C3%B3n-0.4.0-ff7a45)
![Windows](https://img.shields.io/badge/para-Windows-0078d4)
![Rust](https://img.shields.io/badge/hecho%20en-Rust-b7410e)
[![Licencia MIT](https://img.shields.io/badge/licencia-MIT-3da639)](LICENSE)

[Qué hace](#qué-hace) · [Empezar](#empezar) · [Cuánto gasta](#cuánto-gasta) · [Preguntas](#preguntas-frecuentes) · [Colaborar](.github/CONTRIBUTING.md) · [English](README.en.md)

<img src="docs/recorrido.webp" width="960" alt="Recorrido por Clipazo: la portada, la galería de un juego y el editor con emojis en la línea de tiempo">

</div>

> [!NOTE]
> En desarrollo. Se ha probado en Windows 11, con VALORANT y gráficas NVIDIA y AMD. Las imágenes muestran juegos inventados y datos de ejemplo.

## Por qué Clipazo

| | |
|---|---|
| 🪶 **Liviano** | Con la ventana cerrada, menos de 10 MB de RAM mientras espera y cerca de 0,2 % del procesador grabando a 60 fps. |
| ⚡ **Rápido** | El video ya está comprimido en la RAM: guardar un clip de 30 segundos tarda unos 25 ms. |
| 🎭 **Reconoce tus reacciones** | Detecta gritos, risas y celebraciones por el sonido de tu voz, y los marca con emojis. |
| 🔒 **Privado** | Sin cuentas, anuncios ni telemetría. Tus clips y tu voz no salen de tu equipo. |

## Qué hace

### Tus clips, como una galería

Una portada con las mejores jugadas, una galería por juego y otra por cada reacción que se repite. "Lo mejor, seguido" las
muestra una tras otra sin crear ningún archivo.

<img src="docs/hub.webp" alt="Pantalla principal con la grabación en curso, la portada y las galerías">

<details>
<summary><b>Ver una galería y el tema claro</b></summary>

<img src="docs/galeria.webp" alt="Galería de un solo juego, con sus clips en mosaico">
<img src="docs/claro.webp" alt="Pantalla principal con el tema claro">

</details>

### Un editor que sabe qué pasó

La línea de tiempo muestra dónde sonó el juego, dónde hablaste y qué sentiste: 😱 grito, 😂 risa, 🥳 felicidad o 🤯 sorpresa.
Si se equivoca, toca el emoji y cámbialo.

<img src="docs/editor.webp" alt="Editor con emojis sobre la línea de tiempo y las opciones para compartir">

- **Clips automáticos:** aprende tu volumen y tu tono normales de voz, y guarda solo cuando gritas, te ríes o celebras.
- **Edits automáticos (opcional):** corta el tiempo muerto, frena en la mejor jugada, acerca la imagen con un grito, la hace
  rebotar con una risa y baja el juego cuando hablas.
- **Compartir rápido:** copia el clip al portapapeles, déjalo liviano para Discord o pásalo a vertical sin abrir el editor.
- **Marca de agua (opcional):** tu nick en la esquina que elijas. Copiar siempre entrega el original.

### Te avisa sin sacarte de la partida

Un letrero confirma que el clip ya está en el disco. Dura dos segundos, no recibe clics y no sale en tus clips.

<img src="docs/aviso.webp" alt="Aviso de clip guardado sobre un juego">

### Y además

- **Detecta tus juegos solo:** los de Steam, Epic, Riot y Xbox, y los que Windows ya reconoce.
- **Hasta 4K y 240 fps**, según lo que aguanten tu pantalla y tu tarjeta gráfica.
- **Sonido en tres pistas:** mezcla, equipo y micrófono. Funciona con audífonos 7.1.
- **Eliges quién comprime:** cualquiera de tus gráficas o el procesador. En automático usa la que dibuja tu pantalla.
- **Muestra lo que gasta:** en vivo y con una prueba que compara cada medición con la anterior.

<details>
<summary><b>Ver el panel de rendimiento y la marca de agua</b></summary>

<img src="docs/rendimiento.webp" alt="Panel con el consumo de procesador y memoria">
<img src="docs/marca.webp" alt="Ajustes de la marca de agua">

</details>

## Empezar

**[Descargar Clipazo para Windows](https://github.com/Luismo091/clipazo/releases/latest/download/clipazo.exe)** · [Novedades de cada versión](https://github.com/Luismo091/clipazo/releases)

No se instala: abre `clipazo.exe` y juega. El programa no está firmado, así que Windows puede mostrar "Windows protegió su PC";
para abrirlo, elige "Más información" y "Ejecutar de todas formas". Si prefieres, también puedes [compilarlo](#compilar).

| Tecla | Qué hace |
|---|---|
| `F8` | Guarda los últimos 30 segundos |
| `F7` | Marca un momento para encontrarlo después |

Al cerrar la ventana, Clipazo sigue grabando desde la bandeja de Windows sin gastar memoria en la interfaz. Los clips quedan en
`Videos\Clipazo` y los ajustes en `%APPDATA%\Clipazo\clipazo.toml`.

Los edits y la exportación necesitan [ffmpeg](https://ffmpeg.org); grabar no.

<details>
<summary><b>Teclas del editor</b></summary>

| Tecla | Qué hace |
|---|---|
| `espacio` | Reproduce o pausa |
| `←` `→` | Salta 5 s; con `Shift`, 1 s |
| `↑` `↓` | Va de una reacción a otra |
| `,` `.` | Avanza un cuadro |
| `I` `O` | Marca el inicio y el final |
| `Supr` | Elimina el clip |
| `Esc` | Vuelve |

</details>

## Cómo funciona

```mermaid
flowchart LR
  J[Juego] -->|captura de Windows| G[Tarjeta gráfica<br>comprime]
  S[Sonido y micrófono] --> C
  G --> C[(Cinta en RAM<br>últimos minutos)]
  S --> D[Detector de reacciones]
  T[F8] --> K
  D --> K{Guardar}
  C --> K
  K --> M[Clip MP4<br>sin recodificar]
```

Nada se escribe al disco hasta que guardas un clip. Clipazo no se engancha al juego ni lee su memoria: usa la captura de
pantalla propia de Windows, y el aviso es una ventana normal encima.

## Cuánto gasta

Medido con `clipazo-consola banco` a 1080p en un portátil con Ryzen 7 8845HS y RTX 4050:

| | Procesador | RAM, sin la cinta | Memoria de la gráfica |
|---|---|---|---|
| Esperando un juego, con la ventana cerrada | menos de 0,01 % | menos de 10 MB | nada |
| Grabando a 60 fps | 0,2 % del total | 50 MB | 104 MB |
| Grabando a 120 fps | 0,4 % del total | 60 MB | 104 MB |

La cinta va aparte y pesa lo que digan su duración y los Mbps: dos minutos a 30 Mbps son 450 MB. En un menú o un
lobby pesa cerca de un tercio menos, porque una imagen quieta no necesita más. Después de un rato quieto, la acción puede ir
hasta 1,5 veces los Mbps elegidos, y la cinta pesar eso mismo. Con la ventana tapada por el juego, la interfaz no gasta procesador.
Con la ventana delante y la portada reproduciendo videos son entre 1 y 2 % y 210 MB; al cerrarla se libera todo.

<details>
<summary><b>Más mediciones y cómo hacerlas en tu equipo</b></summary>

Lo que comprime cada opción de ese portátil a 1080p, y lo que gasta el motor capturando la pantalla a 120 fps:

| | Llega a | Procesador |
|---|---|---|
| NVIDIA RTX 4050 | 578 fps | 0,3 % |
| AMD Radeon integrada | 164 fps | 0,5 % |
| Procesador | 313 fps | 12,6 % |

Ajustes, Avanzado, Comparar hace esta medición en tu equipo. Cada aviso dentro del juego cuesta unos 30 ms de un solo núcleo.

La RAM es la que está de verdad en uso, la misma del Administrador de tareas. Los controladores de video reservan
bastante más y no la tocan.

### Medir en tu equipo

- **Ajustes, Rendimiento:** lo que gasta Clipazo ahora mismo y una prueba de medio minuto que se compara con la anterior.
  Las últimas 20 quedan en `%APPDATA%\Clipazo\rendimiento.json`.
- **`clipazo-consola banco`:** la prueba completa en menos de un minuto. Saca una tabla y un archivo con los datos en la
  carpeta actual; con `--comparar anterior.json` muestra qué cambió y con `--aviso` mide también el letrero.
- **`clipazo-consola medir`:** lo mismo, grabando tu pantalla solo en la RAM.

La prueba graba siempre las mismas imágenes inventadas, así que dos corridas se pueden comparar. Aun así, repite: con otros
programas trabajando las cifras de procesador cambian hasta un 50 %, y el porcentaje de la gráfica depende del reloj al que ella decida ir.

</details>

## Compilar

Necesitas Windows, [Rust](https://rustup.rs), [Node](https://nodejs.org), [pnpm](https://pnpm.io) y las herramientas de C++ de Visual Studio.

```powershell
git clone https://github.com/Luismo091/clipazo.git
cd clipazo/interfaz
pnpm install
pnpm tauri build --no-bundle
```

El programa queda en `target/release/clipazo.exe`. Para desarrollar, mira la [guía para colaborar](.github/CONTRIBUTING.md).

| Carpeta | Contenido |
|---|---|
| `nucleo/` | Cinta, MP4, detector de reacciones, plan de edición y biblioteca. Sin dependencias de Windows. |
| `motor/` | Captura, codificación en la tarjeta gráfica, sonido, atajos y edits. Incluye una versión de consola. |
| `interfaz/` | La ventana (Preact) y la aplicación (Tauri). |
| `herramientas/` | Genera los créditos y las imágenes de esta página. |
| `docs/` | Las imágenes de esta página. |
| `diseno/` | Prototipo inicial. |

## Preguntas frecuentes

<details>
<summary><b>¿Me pueden sancionar por usarlo?</b></summary>

Clipazo no modifica el juego, no lee su memoria ni mete código en él. Aun así, cada juego decide sus reglas y nadie puede
garantizarlo por ellos: ante la duda, revisa las del tuyo.
</details>

<details>
<summary><b>¿Por qué no veo el aviso dentro del juego?</b></summary>

En pantalla completa exclusiva, el juego tapa cualquier otra ventana. Usa el modo de ventana sin bordes. El clip se guarda igual.
</details>

<details>
<summary><b>¿Mi voz se envía a algún lado?</b></summary>

No. Las reacciones se reconocen en tu equipo y el programa no hace conexiones a internet. La interfaz usa WebView2, un componente
de Windows que Microsoft actualiza por su cuenta.
</details>

<details>
<summary><b>¿Funciona en Linux o Mac?</b></summary>

No. La captura, el sonido y la codificación usan funciones de Windows. El núcleo sí es portable.
</details>

## Lo que sigue

- [ ] Probar con Fortnite
- [ ] Panel rápido dentro del juego
- [ ] Separar el chat de voz del sonido del juego
- [ ] Detectar bajas en la imagen, además de la voz
- [ ] Límite de espacio en disco que respete los clips fijados

Los cambios de cada versión están en el [historial](CHANGELOG.md).

## Colaborar

Las ideas, los reportes y los cambios son bienvenidos. Empieza por la [guía](.github/CONTRIBUTING.md), [reporta un
problema](https://github.com/Luismo091/clipazo/issues/new/choose) o lee cómo avisar de una [falla de seguridad](.github/SECURITY.md).

## Créditos y licencias

El código de Clipazo tiene [licencia MIT](LICENSE): puedes usarlo, cambiarlo y compartirlo si conservas el aviso de autoría.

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
