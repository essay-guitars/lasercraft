<p align="center">
  <img src="crates/ui-kit/assets/icon.png" width="128" alt="LaserCraft icon">
</p>

<h1 align="center">LaserCraft</h1>

<p align="center">
  <b>From artwork to laser in four steps.</b><br>
  Import an SVG or a photo, decide what the laser does with each line, and run it –<br>
  over USB, or from an SD card with the job starting right where the head is.
</p>

<p align="center">
  <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue" alt="License: MIT OR Apache-2.0"></a>
  <img src="https://img.shields.io/badge/macOS-universal-lightgrey" alt="macOS universal">
  <img src="https://img.shields.io/badge/Windows-x64-lightgrey" alt="Windows x64">
  <img src="https://img.shields.io/badge/web-Chrome%20%7C%20Edge-lightgrey" alt="Web: Chrome or Edge">
  <img src="https://img.shields.io/badge/made%20with-Rust-orange" alt="Made with Rust">
</p>

<p align="center">
  <a href="docs/manual/README.md">User manual</a> ·
  <a href="docs/handbuch/README.md">Handbuch (Deutsch)</a> ·
  <a href="#download">Download</a> ·
  <a href="#build-from-source">Build from source</a>
</p>

<p align="center">
  <img src="docs/handbuch/bilder/01-ueberblick.png" width="900" alt="LaserCraft with a project open in the Program workspace">
</p>

---

## Why LaserCraft

- **Made for the workshop, not the cloud.** No account, no telemetry, no internet. LaserCraft only talks to your files and your laser.
- **One clear workflow.** Four workspaces – *Device*, *Design*, *Program*, *Laser* – in the order you need them.
- **Safe by default.** Trace the frame, do a dry run with the laser off, and confirm before anything burns.
- **SD card jobs that start at the head.** Export G-code that uses the current head position as the origin – no more trips to home or to the centre.
- **Small and fast.** A single native app, written in Rust. Desktop and web from the same code.

## What it does

| | |
|---|---|
| **Import** | SVG (with a resolution prompt for pixel-sized files), PNG, JPG, PGM and LaserCraft projects – drop them on the canvas |
| **Arrange** | select, move, scale, rotate, flip, duplicate; exact values in mm; a tree of imports, groups and shapes with show/hide |
| **Operations** | **Draw**, **Fill** (lines or zigzag, any angle), **Cut** (multiple passes) and **Raster** (threshold, Floyd-Steinberg or greyscale) – each with its own colour, power, speed and passes |
| **Presets** | save settings per material and reuse them, e.g. *plywood 3 mm cut* |
| **Machines** | GRBL, Marlin and Smoothieware; profiles for common diode and CO₂ lasers; any origin corner or centre |
| **Run** | connect over USB, jog, set the origin, simulate, frame, dry run, send – with progress, remaining time, pause and stop |
| **Terminal** | see every line sent and received, and type your own commands while connected |
| **Export** | G-code for any sender, or for an SD card with the job starting at the laser head |
| **Comfort** | English and German, dark and light, recent projects, separate remembered folders, dockable panels |

## How it works

<table>
  <tr>
    <td width="50%" valign="top">
      <b>1 · Device</b><br>
      Pick a profile, set the work area and the origin. Once per laser.<br><br>
      <img src="docs/handbuch/bilder/05-geraet.png" alt="The Device card">
    </td>
    <td width="50%" valign="top">
      <b>2 · Design</b><br>
      Import artwork, place and size it exactly.<br><br>
      <img src="docs/handbuch/bilder/09-auswahl.png" alt="A selected shape with its handles">
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <b>3 · Program</b><br>
      Choose a tool, select the shapes, set power and speed. Everything else dims while you work.<br><br>
      <img src="docs/handbuch/bilder/13-operation-dialog.png" alt="Setting up a Fill operation">
    </td>
    <td width="50%" valign="top">
      <b>4 · Laser</b><br>
      Connect, simulate, trace the frame, dry run – then confirm and burn.<br><br>
      <img src="docs/handbuch/bilder/15-laser.png" alt="The Laser workspace with the terminal open">
    </td>
  </tr>
</table>

The [user manual](docs/manual/README.md) walks through every step with screenshots.

## Jobs from an SD card

Laser outside because of the smoke, laptop inside because of the cold? Export with **File → Export G-code, start at laser head (SD card)…**, move the head to where the artwork should start, and run the file from the card. The job begins exactly there, and the laser's normal origin is restored afterwards.

<p align="center">
  <img src="docs/handbuch/bilder/21-sd-export.png" width="420" alt="The File menu with the SD card export">
</p>

## Download

Ready-made builds for macOS (Apple Silicon and Intel) and Windows are attached to the [releases](https://github.com/essay-guitars/lasercraft/releases).

- **macOS:** unzip, then open `LaserCraft.app`. It is not notarised: on first start use *System Settings → Privacy & Security → Open Anyway*.
- **Windows:** run `LaserCraft-…-windows.exe`, no installation. SmartScreen may warn: *More info → Run anyway*.
- **Web:** build it yourself (below) and open it in Chrome or Edge – those support the serial port.

## Privacy

LaserCraft contains no network code: no updates, no analytics, no accounts. The desktop builds link no networking libraries at all. It reads and writes your files, keeps a list of recent projects and folders in your settings folder, and talks to the laser over the serial port.

## Build from source

Rust only, no Node or other runtime needed.

1. **Rust** via [rustup](https://rustup.rs). On macOS with Homebrew: `brew install rustup && rustup default stable`, and put `/opt/homebrew/opt/rustup/bin` first in `PATH` (otherwise the wasm check is skipped). Elsewhere: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`.
2. **Components** for the checks: `rustup component add rustfmt clippy`.
3. **Web target** (for the browser build and `cargo xtask wasm`): `rustup target add wasm32-unknown-unknown`.
4. **Trunk** (builds and serves the web page): `cargo install trunk --locked`.
5. **Linux only**: the desktop app needs the usual GUI development packages (untested), for example on Debian/Ubuntu `sudo apt install build-essential pkg-config libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev`.

```sh
cargo run -p lasercraft --release            # desktop app (files given on the command line open)
cd apps/lasercraft && trunk serve --release  # web app, Chrome or Edge for the serial port
cargo xtask dist                             # LaserCraft.app (+ zip) and the Windows .exe in target/dist
cargo xtask ci                               # layers, skills, fmt, clippy, tests, wasm check
```

The app starts in the system language (English or German); a button in the app bar switches it.

For contributors: the architecture and plan are in [docs/plan.md](docs/plan.md), the rules for contributors and agents in [AGENTS.md](AGENTS.md).

## License

Licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. The bundled fonts Inter and Noto Sans KR are under the SIL Open Font License.

> **Laser safety:** never leave a running laser unattended, wear glasses rated for its wavelength, extract the smoke, and never cut PVC.
