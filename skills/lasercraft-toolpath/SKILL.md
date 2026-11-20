---
name: lasercraft-toolpath
description: "Use when changing operations (cut, fill, raster), toolpath generation, path optimisation or G-code dialects."
---

# Toolpaths and G-code

- Operations: cut (follow paths), fill (hatch areas), raster (burn bitmaps line by line).
- Optimise order and direction to cut travel time; never change what is burned.
- A dialect (GRBL, Marlin, Smoothie, ...) only changes syntax and capabilities (for example M3/M4, S range, G0/G1 laser mode).
- Output is deterministic: same document and machine give byte-identical G-code. Cover each operation and dialect with golden files.
- Provide time and energy estimates from the same path data the G-code is built from.
