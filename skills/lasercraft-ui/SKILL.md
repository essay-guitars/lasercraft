---
name: lasercraft-ui
description: "Use when adding or changing a dialog, panel, menu, ribbon item, camera input, icon or colour."
---

# UI

The UI language follows SolidCraft's concepts, drawn and written independently.

- The UI is thin: it reads engine state and acts through commands.
- One outer container type for every panel, dialog, menu and popup; no raw egui windows or frames in feature code.
- Colours, sizes and spacing come from theme tokens; no literal colours.
- One camera path for every canvas (2D: pan and zoom, no orbit); never hand-roll camera input.
- Ribbon with tabs, an app bar and panels for document tree, operations, machine and material, G-code preview, jog and console.
- Labels go through the text catalog, never inline literals.
