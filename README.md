# LaserCraft

A pure-Rust 2D laser CAM app for desktop and web: import artwork, define operations (cut, fill, raster), get safe, optimised G-code.

Working name. Licensed under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE), at your option. Fonts: Inter and Noto Sans KR under the SIL Open Font License. User manual: [English](docs/manual/README.md) · [Deutsch](docs/handbuch/README.md). Plan: [docs/plan.md](docs/plan.md). Contributors and agents: [AGENTS.md](AGENTS.md).

## Toolchain

Rust only, no Node or other runtime needed.

1. **Rust** via [rustup](https://rustup.rs). On macOS with Homebrew: `brew install rustup && rustup default stable`, and put `/opt/homebrew/opt/rustup/bin` first in `PATH` (otherwise the wasm check is skipped). Elsewhere: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`.
2. **Components** for the checks: `rustup component add rustfmt clippy`.
3. **Web target** (for the browser build and `cargo xtask wasm`): `rustup target add wasm32-unknown-unknown`.
4. **Trunk** (builds and serves the web page): `cargo install trunk --locked`.
5. **Linux only**: the desktop app needs the usual GUI development packages (untested), for example on Debian/Ubuntu `sudo apt install build-essential pkg-config libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev`.

## Build and run

```sh
cargo run -p lasercraft --release            # desktop app (files given on the command line open)
cd apps/lasercraft && trunk serve --release  # web app, Chrome or Edge for the serial port
cargo xtask dist                             # LaserCraft.app (+ zip) and the Windows .exe in target/dist
cargo xtask ci                               # layers, skills, fmt, clippy, tests, wasm check
```

The app starts in the system language (English or German); a button in the toolbar switches it.
