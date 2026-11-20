---
name: lasercraft-tests
description: "Use when writing or running tests, or adding golden files."
---

# Tests

- Run `cargo xtask ci` (layers, skills, fmt, clippy, tests) before every commit.
- A regression test goes in the area's existing test module or file, not a new per-bug file.
- G-code is tested with golden files; update one only when the change is intended and reviewed.
- Add hostile-input cases (empty, NaN, huge, degenerate) next to the code that parses or generates.
- Test components on plain data, without the app.
