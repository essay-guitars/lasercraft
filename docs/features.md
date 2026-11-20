# Feature inventory

Source: LaserWeb4's README (supported firmwares, community wishlist), its public feature areas, and general knowledge of laser CAM workflows. No LaserWeb source code was read or copied. This is a list of what to build in our own way, with where we aim to do better.

Priority: **MVP** (phase 1-3), **Next** (phase 4), **Later**.

## Document and canvas
| Feature | Prio | Our take |
|---|---|---|
| 2D canvas with pan, zoom, work-area outline and grid | MVP | one shared camera path, 2D only |
| Select, move, rotate, scale, mirror, align, distribute | MVP | every action a command, undoable |
| Layers and an object tree with visibility and lock | MVP | |
| Units mm/inch, origin selection | MVP | explicit machine origin in the profile |
| Duplicate, array (grid/circular) | Next | |

## Import
| Feature | Prio | Our take |
|---|---|---|
| SVG (paths, shapes, transforms, units) | MVP | hostile-input safe, bounded |
| DXF (lines, arcs, polylines, circles, splines) | MVP | |
| Bitmaps (PNG, JPG, BMP) | MVP | |
| Text with fonts converted to paths | Next | |
| Paste from clipboard, drag and drop | Next | |

## Operations
| Feature | Prio | Our take |
|---|---|---|
| Cut (inside, outside, on path), multi-pass, kerf offset | MVP | |
| Fill / hatch (angle, spacing, cross-hatch, bidirectional) | MVP | |
| Raster / image engraving (dithering, threshold, grayscale, DPI, overscan) | MVP | choose dither per operation, live preview |
| Vector from bitmap (trace) | Next | |
| Lead-in/out, tabs, corner power, air assist, Z step per pass | Next | |
| Order of operations, enable/disable, per-operation preview | MVP | |

## G-code and optimisation
| Feature | Prio | Our take |
|---|---|---|
| G-code export per machine dialect | MVP | dialect = syntax and capabilities only |
| Dialects: GRBL, GRBL-LPC/ESP32/Mega, Smoothieware, Marlin, Repetier, RepRapFirmware, TinyG | MVP: GRBL, Marlin, Smoothieware; Next: rest | golden files per dialect |
| Travel optimisation (fewer G0 moves, e.g. nearest neighbour plus 2-opt) | MVP | community wishlist item in the reference |
| Raster TSP-vector style engraving | Later | wishlist item in the reference |
| Time and energy estimate | MVP | from the same path data as the G-code |
| Validation against work area, power and feed limits | MVP | blocks unsafe output |
| Pre/post-amble, custom header and footer | MVP | |

## Machine and materials
| Feature | Prio | Our take |
|---|---|---|
| Machine profiles (bed size, origin, S range, laser mode, dialect) | MVP | import/export as files |
| Material database (power, feed, passes per material and thickness) | MVP | open data, own content |
| Test grids (power/speed matrix) | Next | |

## Preview
| Feature | Prio | Our take |
|---|---|---|
| G-code preview with travel and burn moves | MVP | colour by power or pass |
| Simulation with playback and time scrubbing | Next | |
| Raster result preview | MVP | |

## Machine control
| Feature | Prio | Our take |
|---|---|---|
| Serial connection (desktop), WebSerial (web) | Next | no separate server needed |
| Jog, home, zero, laser test fire (guarded) | Next | explicit user action, power-capped |
| Frame (bounding box at zero power), dry run | MVP/Next | first-class commands |
| Console, status, alarms | Next | |
| Macros | Later | |
| Camera overlay and marker alignment | Later | |

## Project and platform
| Feature | Prio | Our take |
|---|---|---|
| Project save/load, autosave | MVP | versioned format with migrations |
| Undo/redo, command history | MVP | |
| Desktop (macOS, Windows, Linux) and web (wasm32) | MVP | |
| Headless CLI and MCP tools | MVP/Next | agents can run the whole pipeline |
| Localisation | Next | text catalog from day one |
