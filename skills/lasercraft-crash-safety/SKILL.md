---
name: lasercraft-crash-safety
description: "Use when writing non-test Rust or handling imported files, user input or machine responses."
---

# Crash safety

- No `unwrap`, `expect`, `panic!`, indexing that can go out of bounds or `unsafe` in non-test code (workspace lints deny them).
- Return `Result`; give errors a message a user can act on.
- Treat every file (SVG, DXF, bitmap, project) and every serial line as hostile: bound sizes, depths and counts, reject NaN and infinity.
- Test hostile inputs: empty, huge, NaN, degenerate geometry.
