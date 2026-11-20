---
name: lasercraft-layers
description: "Use when deciding which crate code belongs in, adding a crate, or touching dependencies between crates."
---

# Layers

| Layer | Crates | Role |
|---|---|---|
| L0 | `geom2d` | points, paths, transforms, offset, boolean |
| L1 | `import`, `raster`, `toolpath` | file import, bitmap processing, toolpath generation |
| L2 | `doc` | project, objects, operation list, parameters |
| L3 | `io` | project file, G-code dialects, SVG export |
| L4 | `engine` | session and command registry |
| L5 | `ui-egui`, `mcp`, `machine` | front end, MCP tools, serial link |
| shared | `theme`, `ui-kit`, `ui-text`, `ui-registry`, `control`, `viewport2d` | depend only on other shared crates and external crates |
| apps | `lasercraft`, `lasercraft-cli`, `lasercraft-web` | binaries |

- A crate depends only on strictly lower layers, shared crates and external crates.
- UI toolkits (egui, wgpu, winit) appear only in L5, apps and shared crates.
- Adding a crate: add a row to `LAYERS` in `xtask/src/main.rs` and to this table, then run `cargo xtask layers`.
