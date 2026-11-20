---
name: lasercraft-machine-safety
description: "Use when generating or sending G-code, or touching power, feed, work area, jog or serial code."
---

# Machine safety

- Validate before output: every move inside the machine work area; power within 0..=100 % and the machine's S range; feed within the machine's limits.
- Every program ends with the laser off (M5) and begins with a known state; an error mid-way must not leave the laser on.
- Dry-run (no laser) and frame (bounding box at zero power) are first-class commands.
- Sending to a machine requires an explicit user action; programmatic calls default to export only.
- Never trust machine responses; bound and validate them.
