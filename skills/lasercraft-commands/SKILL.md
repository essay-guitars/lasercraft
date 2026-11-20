---
name: lasercraft-commands
description: "Use when adding or changing a command, or deciding where an action's logic lives."
---

# Commands

- Every user action is a command registered in `engine` and run as `session.run(id, params)`. UI, CLI and MCP all go through it.
- A command never opens a dialog. A dialog is a form that builds the command's parameters.
- A command has a stable dotted id (`doc.clear`, `op.add`), typed parameters and a typed result; errors are `Result`, never panics.
- Commands that change the document are undoable.
- Logic belongs in the lowest layer that can hold it; the engine only orchestrates.
