# LaserCraft: instructions for agents

LaserCraft is a pure-Rust 2D laser CAM app (desktop and web): it turns vector and bitmap artwork into safe, optimised G-code. This file is a router: the hard rules, then the skill to read for your task. The plan is `docs/plan.md`.

## Hard rules (what enforces each)
- Independent: never copy another product's code, icons, text or templates. SolidCraft and LaserWeb are inspiration for structure and features only; re-derive behaviour from documentation and observation. `skills/lasercraft-ground-rules/SKILL.md`.
- Licence is MIT OR Apache-2.0; no GPL/LGPL/AGPL code, not even reading it (LaserWeb is AGPL).
- Never crash: no unwrap/expect/panic/unsafe in non-test code, errors are `Result`, input is hostile: `cargo clippy -D warnings`. `skills/lasercraft-crash-safety/SKILL.md`.
- Laser safety: every G-code output is validated against the machine's work area and power limits and ends with the laser off (M5). `skills/lasercraft-machine-safety/SKILL.md`.
- Everything is a command; programmatic calls never open dialogs. `skills/lasercraft-commands/SKILL.md`.
- Layering: a crate depends only downward; UI toolkits only in L5, apps and shared crates: `cargo xtask layers`. `skills/lasercraft-layers/SKILL.md`.
- One outer UI container, one camera path, colours from theme tokens. `skills/lasercraft-ui/SKILL.md`. `cargo xtask ui-containers` forbids raw `egui::Window/Frame/Panel` and colour literals in UI feature code; `cargo xtask lists` keeps the text catalog sorted and in step with the `t("key")` calls. `cargo xtask wasm` checks that everything but the CLI builds for `wasm32-unknown-unknown` (skipped with a message when the target is missing).
- Application code is Rust only and builds for wasm32.
- G-code output is deterministic and covered by golden files. `skills/lasercraft-toolpath/SKILL.md`.
- A regression test goes in the area's existing test file, never a per-bug file. `skills/lasercraft-tests/SKILL.md`.
- English throughout.
- Run `cargo xtask ci` before every commit; `cargo xtask skills` checks this file and `skills/`.

## Working on X: read the skill first
| Working on | Read |
|---|---|
| Licences, assets, clean-room, inspiration rules | `skills/lasercraft-ground-rules/SKILL.md` |
| Non-test Rust, hostile input | `skills/lasercraft-crash-safety/SKILL.md` |
| A command, a crate boundary | `skills/lasercraft-commands/SKILL.md` |
| Where code belongs, a new crate | `skills/lasercraft-layers/SKILL.md` |
| A dialog, panel, camera, icon, colour | `skills/lasercraft-ui/SKILL.md` |
| Toolpaths, operations, G-code, dialects | `skills/lasercraft-toolpath/SKILL.md` |
| Power, feed, work area, machine output | `skills/lasercraft-machine-safety/SKILL.md` |
| Writing or running tests | `skills/lasercraft-tests/SKILL.md` |
