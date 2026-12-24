<div align="center">

<img src="interfaz/icono.svg" width="96" alt="Clipazo logo">

# Clipazo

**Save the play that just happened, without slowing down your PC.**

A lightweight game clip recorder for Windows, written in Rust.

[Español](README.md)

<img src="docs/recorrido.webp" width="960" alt="Tour of Clipazo: home, a game gallery and the editor with emoji on the timeline">

</div>

> [!NOTE]
> Work in progress, and the app itself is in Spanish. Tested on Windows 11 with VALORANT, on NVIDIA and AMD graphics. The images show made-up games and sample data.

## Features

- **Instant clips:** the last few minutes stay compressed in RAM. Press `F8` and they are saved without re-encoding.
- **Light:** under 10 MB of RAM while waiting and about 0.2% CPU while recording at 1080p60, with the window closed.
- **Reaction detection:** it recognizes screams, laughs and cheers from the sound of your voice, on your own PC, and marks them with emoji.
- **Clip library:** a home page with your best plays, plus a gallery for each game and each reaction.
- **Automatic edits (optional):** cuts dead time, slows down the best play and zooms in when you scream.
- **Quick sharing:** copy to the clipboard, shrink for Discord or convert to vertical.
- **In-game notice:** a two-second banner confirms the clip was saved. It never shows up in your clips.
- **Up to 4K and 240 fps**, with separate system and microphone audio tracks.
- **Private:** no accounts, ads or telemetry.

It does not hook into the game or read its memory; it uses the screen capture built into Windows.

## Download

**[Download Clipazo for Windows](https://github.com/Luismo091/clipazo/releases/latest/download/clipazo.exe)**

There is nothing to install: open `clipazo.exe` and play. The program is not signed, so Windows may show "Windows protected your PC"; to open it, choose "More info" and then "Run anyway".

## Build

You need Windows, [Rust](https://rustup.rs), [Node](https://nodejs.org), [pnpm](https://pnpm.io) and the Visual Studio C++ build tools.

```powershell
git clone https://github.com/Luismo091/clipazo.git
cd clipazo/interfaz
pnpm install
pnpm tauri build --no-bundle
```

The program is written to `target/release/clipazo.exe`. Edits and exports need [ffmpeg](https://ffmpeg.org); recording does not.

Measurements, architecture and FAQ are in the [Spanish README](README.md). Issues in English are welcome.

Clipazo is released under the [MIT license](LICENSE). Third-party licenses are listed in [`licencias.txt`](interfaz/src/licencias.txt).

Clipazo is not affiliated with Riot Games, Epic Games, Discord or any other game or service it mentions.
