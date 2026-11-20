# LaserCraft: Plan

LaserCraft ist eine Rust-App (Desktop + Web), die Vektor- und Bilddaten in sicheren, optimierten G-Code für Lasergeräte umsetzt.

## Vorbilder (nur Orientierung, keine Übernahme)
- **solidcraft**: Architektur (Schichten, Commands, Agents/Skills, xtask-Checks) und UI-Sprache (Ribbon, ein Container-Typ, Theme-Tokens, eine Navigationslogik).
- **LaserWeb4** (AGPL): nur Feature-Liste und sichtbares Verhalten. Kein Code, keine Icons, keine Texte, keine Templates.
- Eigene Implementierung, eigene Gestaltung, eigene Lizenz (Vorschlag: MIT/Apache-2.0).

## Scope
- Enthalten: 2D-Canvas, Import (SVG, DXF, Bitmap), Objekte und Transformationen, Operationen (Cut, Fill, Raster), Maschinenprofile, Materialpresets, G-Code-Export (Dialekte), Vorschau, Projektdatei.
- Später: Text/Fonts, Tabs, Overscan, Jog/Sender, Makros, Kamera-Ausrichtung, MCP-Tools.
- Ausgeschlossen: 3D-CAD, Mill, Lathe.
- Plattformen: Desktop und Web (wasm32).

## Besser als das Vorbild
- Live-Zeit- und Energieschätzung.
- Undo/Redo über Commands.
- Dry-Run und Rahmenfahrt (Frame).
- Pfadoptimierung (Reihenfolge, Richtung).
- Validierung gegen Arbeitsbereich und Leistungsgrenzen.
- Headless-CLI und MCP für Agenten.
- Deterministischer G-Code, abgesichert durch Golden-File-Tests.

## Architektur
| Schicht | Crates | Inhalt |
|---|---|---|
| L0 | `geom2d` | Pfade, Beziers, Offset, Boolean, Transformationen |
| L1 | `import`, `raster`, `toolpath` | SVG/DXF/Bitmap/Font; Dithering, Vektorisierung; Cut/Fill/Raster-Pfade, Optimierung |
| L2 | `doc` | Projekt, Ebenen, Objekte, Operationsliste, Parameter |
| L3 | `io` | Projektdatei, G-Code-Dialekte (GRBL, Marlin, Smoothie, ...), SVG-Export |
| L4 | `engine` | Session, Command-Registry mit I/O-Schemas |
| L5 | `ui-egui`, `mcp`, `machine` | Frontend, MCP-Tools, Serial/WebSerial |
| shared | `theme`, `ui-kit`, `ui-text`, `ui-registry`, `control`, `viewport2d` | eigene Crates, untereinander und von außen unabhängig |
| apps | `lasercraft`, `lasercraft-cli`, `lasercraft-web` | Desktop, headless, Browser |

Regeln: nur nach unten abhängen; UI-Toolkits nur in L5, Apps und shared; alles ist ein Command; kein `unwrap`/`expect`/`panic`/`unsafe` in Produktivcode; Eingaben gelten als feindlich; Rust only und wasm-fähig; Farben nur aus Theme-Tokens.

Laser-Sicherheit: Leistung und Vorschub werden begrenzt, der Arbeitsbereich wird geprüft, jede Ausgabe endet mit Laser aus (M5), Dry-Run ist verfügbar.

## UI
Ribbon mit Tabs, App-Bar, ein einheitlicher Container für Panels, Dialoge und Menüs, Panels als Formulare für Commands, eine Kamera-/Navigationslogik (2D, ohne Orbit), Theme-Tokens, eigene Icons.
Panels: Dokumentbaum, Operationen, Maschine/Material, G-Code-Vorschau, Jog, Konsole.

## Agents und Skills
- `AGENTS.md` als Router mit Hard Rules; `CLAUDE.md` verweist darauf.
- `skills/lasercraft-*`: ground-rules, layers, commands, ui, ui-text, crash-safety, tests, file-formats, toolpath, machine-safety, gcode-dialects, packaging, contributing, agent-tools.
- `cargo xtask`: layers, shared, ui-containers, skills, lists, wasm, ci.

## Status
- Phase 0 done.
- Phase 1 vertical slice done: SVG import (all path commands incl. arcs, quadratic and smooth curves; rect, line, polyline, polygon, circle, ellipse; `transform` on shapes and groups; real sizes from `width`/`height`/`viewBox` and units mm, cm, in, px, pt, pc; rounded rects supported), cut operation with nearest-neighbour ordering, fill/hatch (even-odd, angle, spacing, bidirectional), time estimate, validated GRBL output with a golden file, `lasercraft-cli`.
- G-code dialects: GRBL, Marlin, Smoothieware (`Machine.dialect`, engine command `machine.dialect`, CLI `--dialect`, one golden file per dialect).
- Raster engraving (binary): PNG/JPEG/PGM import (grayscale; transparency counts as white), threshold or Floyd-Steinberg, scanline runs by line spacing, bidirectional, CLI `--image`. Grayscale mode: power follows darkness in 16 steps (`Move::Shade`).
- Project file (`project` crate, L3): versioned JSON (`version` 1), atomic save, hostile-input tests; engine `project.export`/`project.import`, CLI `--save-project`/`--project`.
- Undo/Redo in the engine (`edit.undo`, `edit.redo`): snapshots of the document, 50 steps, images shared via `Arc`; a failing command changes nothing.
- Exact SVG sizes: px and unitless values use a resolution (default 96 dpi) and are asked for at import (`svg.inspect` reports `needs_dpi` and the size; `import.dpi N`; CLI `--dpi`, prompt on a terminal, otherwise a warning with 96 dpi). Sizes in mm/cm/in/pt/pc with a viewBox are exact without asking. Curves are flattened by tolerance (default 0.005 mm), not by fixed segment counts. DXF is dropped; SVG is the only vector import.
- Rounded rects (`rx`/`ry`, radii clamped like SVG) and raster overscan (`op.raster … overscan MM`, CLI `--overscan`, laser-off lead-in/out clamped to the work area, stored in the project file).
- Machine profiles and material presets: small versioned JSON files (`kind` "machine"/"preset", in the `project` crate); engine `machine.import`/`machine.export`, `preset.apply`/`preset.export` (undoable); CLI `--machine`, `--preset`. A preset replaces the operation list; an explicit `--dialect` wins over the profile.
- Phase 2 first slice done: shared crates `ui-text`, `theme`, `viewport2d`, `ui-kit`; `ui-egui` (`App::ui` host-independent, state with preview/estimate cache, canvas with grid, work area, objects and toolpaths, panels, dpi dialog for px SVGs, undo/redo shortcuts, copy G-code, native drag and drop) and the eframe shell `apps/lasercraft` (files on the command line open). Headless smoke test draws every screen. Operations are editable in the panel (engine `op.set`/`op.remove`/`op.move`; a drag is one undo step) and a placed image is previewed as a texture. Not yet: web drops (async), file dialog, xtask checks `ui-containers`/`lists`/`wasm`.
- Built-in machine profiles (4) and material presets (4) shipped as embedded JSON in `crates/project/data/` (`machine.builtin`, `preset.builtin`, `profiles.list`, CLI `builtin:ID`); presets are starting points to test on scrap. Compact G-code (`Machine.compact`, `machine.compact on|off`, CLI `--compact`): no repeated `G0`/`G1`, unchanged axes or feed; default output and golden files unchanged. Phase 1 is complete.
- Crates unblocked (2026-11-17): the proxy blocked some crates; the user placed them in `~/.cargo/registry/cache/index.crates.io-*/` (they must be gzip; browsers may unpack them, then `gzip -n -c` again). The UI crates are back in the workspace and CI includes them. Do not work around the proxy.
- Phase 1 complete; phase 2 first slice complete (see above). Last CI run green. Nothing is committed to git yet.

## Weiter (Stand 2026-11-18, nächste Schritte in dieser Reihenfolge)
Done 2026-11-18: xtask checks `ui-containers` and `lists` (part of `cargo xtask ci`); Open…/Save project…/Export G-code… in the toolbar (`crates/ui-egui/src/files.rs`, `rfd` async dialogs + `pollster`, results come back through a channel polled per frame; export commands run at the click). Not operated by eye yet; on Linux `rfd`'s default `gtk3` feature needs system libs (revisit with the Linux build: `xdg-portal`).
Done 2026-11-18 (later): items, transforms and layers. `Document.items` (`Item` = geometry + `Transform` x/y/rotation/scale) replaces `objects`; SVG imports append items; engine `item.move|place|size|rotate|flip|layer|delete|duplicate` (drags coalesce into one undo step); `Operation.layer` burns only the items on that layer (raster ignores layers); project format v2 (v1 still loads; profiles keep their own version 1); canvas: click selects, drag moves, layer colours from the theme; panel: item list and numeric X/Y/W/H/rotation/layer, flip, duplicate, delete; op layer field. Still never operated by eye.
Done: colour to layer on SVG import (`import::parse_svg_by_colour`; one item and layer per stroke/fill colour; new imports are placed right of existing items).
1. Done: canvas handles on the selected item (corners scale about the centre, the round handle rotates; each drag is one undo step). Done (2026-11-18): colour table instead of named layers. `Document.palette` maps an imported colour to a layer (stable across imports, saved in the project file as an optional `palette` field, format version unchanged); the operations on a layer are that colour's preset. The "Colours" panel lists each colour with its operations; a colour without an operation is not burned; `layer.op <layer> cut|fill` adds one in a single undo step. Not yet: merging near-identical colours, shared presets that update all colours using them. Bitmaps have no colour: they only get Raster (grayscale = intensity).
Done (2026-11-18): multi-select and a turning selection frame. `State.selected` is a list (click, shift/cmd-click toggles, rubber band on empty canvas, Cmd+A, Delete); drags move the whole selection (`group.move`), corners scale and the round handle turns it about the box centre (`group.scale`/`group.rotate`, stepwise, one undo step per drag; `Session::end_gesture` at drag end), `group.delete`. A single item's frame is the item's own box and turns with it (`Item::corners`); several items are boxed upright. Imports select every new item. Not yet operated by eye.
Done (2026-11-18): the placed bitmap is selectable like an item (id 0, `doc::IMAGE_ID`): drag, corner handles, rotation handle, numeric panel; `Image` has `rotation_deg` (project file field optional) and its pixels are an `Arc<Bitmap>`. A turned image is resampled onto an upright canvas (`toolpath::rotate_bitmap`) before dithering, so raster lines stay horizontal. Still one image per document.
Done (2026-11-19): rulers along the top/left canvas edge and a user zero point (`doc::Origin`: lower/upper left/right or centre, `machine.origin` command, stored in the project's machine block). It is display only: X/Y fields, rulers and the cursor readout use it (fields show the box corner nearest the origin); G-code stays in the machine frame (lower-left = 0,0). Chosen machine profiles keep it.
Done (2026-11-19): side panels float as rounded cards over the canvas (`ui_kit::floating`); the top bar has the brand mark, a File menu, save/undo/redo icon buttons (code-drawn `ui_kit::Icon`) and document tabs. Several documents: the live one sits in `State`, the others are parked as `Tab`s (session, camera, selection, name); opening a file takes a new tab unless the live one is blank. The serial connection is shared by all tabs. Not yet: unsaved-changes marker/prompt, restoring tabs on start.
Idea (later): material test grids (power/speed, grayscale, engraving depth) whose result is saved as a preset.
Done: preview simulation (`Sim` in `state.rs`: play/pause, slider, head marker; progress is by path length, a run takes 15 s on screen, not machine time).
2. Energy estimate; simulation speed in real machine time.
Done: web build. `cd apps/lasercraft && trunk build` (or `trunk serve`) makes the page (`index.html`, canvas `#lasercraft`); `files.rs` and drops have wasm branches (`spawn_local`, `bytes_async`); `cargo xtask wasm` is part of `ci`. Needs rustup's toolchain first in PATH (`/opt/homebrew/opt/rustup/bin`), else the check is skipped. The bundle builds, the user confirmed (2026-11-18) that `trunk serve --release` runs in the browser. File dialog and drop on the web work too (confirmed).
Done: `crates/grbl` (layer 3, no I/O): reply parser, character-counting `Streamer` (127-byte buffer, pause/resume/abort as real-time bytes, a machine error or alarm stops sending), `dry_run`, `jog`, `frame`; tested against a simulated machine. Done: `crates/serial` (layer 4, native port in a background thread, bounded line length) and the "Connection" panel in `ui-egui` (`link.rs`): connect, live status, jog, frame, dry run, send with a second confirmation, hold/resume, stop (soft reset); jobs only start while the machine is idle; an error or alarm aborts the job with a soft reset. Not yet tried on real hardware. WebSerial transport done (Chrome/Edge; the browser asks for the port on Connect; `.cargo/config.toml` sets `--cfg=web_sys_unstable_apis` for wasm); it compiles but is untried in a browser. Verified against an ESP32 running FluidNC 4.1.1 (native and web): connect, status, jog, frame, dry run and a full job stream. Test machine config: `docs/hardware/fluidnc-test.yaml` (the default config raises a soft-limit alarm for positive coordinates). Next: home/unlock buttons, an energy estimate, a check with a real laser.
3. Phase 4: machine connection (serial on desktop, WebSerial on web; GRBL streaming with status, jog, frame, dry-run, pause/stop), release, MCP tools from the engine commands.
4. Verify on a real machine: built-in presets are unverified starting values; raster overscan/Smoothieware/Marlin/compact output were never run on hardware; check SVG-import exactness against a known ruler/test file.
5. UI polish: layout check by eye (the app was only started for 6 s and smoke-tested, never operated), dpi dialog, canvas behaviour, keyboard shortcuts, a status for long-running work.

Technical notes for the next session:
- Layout: `crates/ui-egui/src/{lib.rs (App, drops, shortcuts), state.rs (State: all non-drawing logic, tested), canvas.rs, panels.rs}`; host `apps/lasercraft` (eframe 0.37, glow). Every document change goes through an engine command (`State::run`); preview/estimate are cached by a revision counter.
- Rules: clippy denies `unwrap`/`expect`/`panic` (also in tests); `cargo fmt --all` before `cargo xtask ci`; all UI texts come from `ui-text` (sorted catalog); egui 0.37 API (`Panel::left(..).show(ui, ..)`, `Context::run_ui`, `DroppedFile` is a trait).
- Tooling quirk: the shell tool sometimes blocks long heredocs; use the edit/create tools, or short commands.

## Phasen
0. Gerüst: Workspace, AGENTS.md, Skills, xtask-Checks, CI.
1. Kern ohne UI: geom2d, doc, engine, CLI. G-Code aus SVG headless, mit Golden-Tests.
2. UI-Shell mit 2D-Viewport und Panels.
3. Raster, Fill, Vorschau, Zeit-/Energieschätzung.
4. Maschinenanbindung, Web-Build, Release.

## Offen
- Entschieden: Lizenz MIT/Apache-2.0. Der Name "LaserCraft" ist vorläufig und darf sich ändern (keine Namensprüfung nötig).
- Feature-Inventar von LaserWeb aus Doku und UI-Verhalten erstellen (ohne Code zu übernehmen).

- App icon: `crates/ui-kit/assets/icon.svg` is the source; `icon.png` (512 px, rendered with macOS `qlmanage`, because resvg is blocked by the proxy) is embedded and used for the window/dock icon, the bar mark and the web favicon. Re-render the PNG when the SVG changes.
- Laser cursor: while connected, the head position from the status reports is drawn on the canvas (glow, ring, cross-hair), eased between reports; polling runs at 10 Hz during a job or jog, else 4 Hz. Assumes the machine reports `MPos` (machine frame).

## Panels (in progress)

Four panels replace the two side cards: Browser, Operations, Tasks, Device. Each has a header (grip, title, `…` menu with collapse / left / right / floating / close, collapse arrow) via `ui_kit::panel`; docked ones stack in a `ui_kit::column`, floating ones are `ui_kit::float` areas. The View menu reopens closed panels. Layout lives in `ui-egui/src/layout.rs`.

Done: chrome, Browser (document root → items, each with its SVG colour swatch), Device (machine + connection), Operations (library: 3 base operations + the 4 material presets + own ones; draft parameters below the list; save as own / delete own / add to tasks; own ones stored as preset files in the user's config folder on desktop, session-only on web), Tasks (provisional: colour table, document operation list, preview, G-code).

Decided, not built yet:
- Browser: document root → one node per imported file → its elements in their hierarchy.
- Operations: base operations (outline, fill, cut) plus the user's own, listed; parameters below the list; edit and save as own operation; delete own ones. This replaces presets and the colour/layer mapping.
- Tasks: drag an operation into the list to create a task; drag shapes from the Browser onto a task; reorder and remove both; "Generate G-code" at the bottom, the result below it can be shown, saved or deleted. Layers go away.
- Device: not connected → connection form; connected → set zero, check size, run job, abort job; second section with laser test and jog joystick.
- Later: Home side bar (file actions, settings, shortcuts, About) as in solidcraft.
- Panel sizing: all cards in a column share one width (drag the inner edge); a card's body height is set by dragging its bottom edge (double-click: fit content); "Maximize" in the `…` menu fills the room left; the body scrolls inside the card (no outer scroll). Floating panels widen at their right edge. Not yet remembered across restarts.

## Workspaces (2026-11-19)
- Design: Browser + Attributes. Program: Browser + Operations list; a ribbon (Draw/Fill/Cut) opens a dialog on the right (shapes, power 1–100 %, speed in mm/min, passes; Fill: spacing, angle, pattern). OK adds the operation, a double click edits it, buttons move/delete. Laser: planned.
- `Operation.items` limits an operation to chosen items (empty = whole layer).

### Imports, Raster, visibility (2026-11-19)

- Several imports (SVG, PNG, JPG) share one document; each is a root node (`source`) under the project node in the browser. The project stays "Untitled" until saved; "Save" writes to the known path, "Save as" asks.
- Raster tool: its selection takes images only; parameters power, speed, passes, spacing, dither, overscan.
- Only Design edits; Program selects; Laser leaves the artwork alone.
- The eye in the browser hides items in the view only. The set is saved in the project (`hidden`); the job and the toolpath preview ignore it.
