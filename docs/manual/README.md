# LaserCraft – User Manual

*[Deutsche Fassung](../handbuch/README.md)*

LaserCraft prepares artwork for your laser and runs it. You import an SVG or an image, decide what should happen to each line (draw, fill, cut, raster), and send the result to the laser – directly over USB or as a G-code file on an SD card.

This manual walks you through the whole process once. You don't need to know anything about G-code.

> The screenshots show the German interface. Switch LaserCraft to English with the language button on the right of the app bar; everything is in the same place.

![LaserCraft after starting](../handbuch/bilder/01-ueberblick.png)

---

## Contents

1. [The screen at a glance](#1-the-screen-at-a-glance)
2. [The workflow in four steps](#2-the-workflow-in-four-steps)
3. [Device: set up your laser](#3-device-set-up-your-laser)
4. [Design: import and arrange artwork](#4-design-import-and-arrange-artwork)
5. [Program: decide what the laser does](#5-program-decide-what-the-laser-does)
6. [Laser: connect, check, run](#6-laser-connect-check-run)
7. [No cable: jobs from an SD card](#7-no-cable-jobs-from-an-sd-card)
8. [Saving and opening projects](#8-saving-and-opening-projects)
9. [Arranging panels](#9-arranging-panels)
10. [Keyboard and mouse](#10-keyboard-and-mouse)
11. [Safety](#11-safety)
12. [Troubleshooting](#12-troubleshooting)

---

## 1. The screen at a glance

![The areas of the window](../handbuch/bilder/02-bereiche.png)

| Area | Where | What for |
|---|---|---|
| **App bar** | very top, dark | the *File* and *View* menus, open documents as tabs, and on the right *Fit*, language and light/dark |
| **Workspace switcher** | top left | switches between *Device*, *Design*, *Program* and *Laser* |
| **Ribbon** | top, next to it | the tools of the current workspace (only in *Program* and *Laser*) |
| **Canvas** | the large area | shows the laser's work area with rulers, grid and your artwork |
| **Panels** | left and right, over the canvas | Browser, Attributes, Operations, Terminal and the tool cards |
| **Status bar** | very bottom | messages such as "Saved" or errors |

The bottom right corner of the canvas always shows the pointer position in millimetres (relative to the device origin).

### Several documents

Each document has a tab in the app bar. *File → New document* opens another one. The **×** appears when you hover over a tab or it is selected.

![Tabs in the app bar|387](../handbuch/bilder/03-tabs.png)

---

## 2. The workflow in four steps

The workspaces are listed in the order you need them:

![The workspace switcher, opened|435](../handbuch/bilder/04-arbeitsbereiche.png)

1. **Device** – once: which laser, how big is the work area, where is the origin?
2. **Design** – import the artwork, set its size and position.
3. **Program** – assign operations to the lines: draw, fill, cut or raster, each with power and speed.
4. **Laser** – connect, simulate, trace the frame, run. Or: export G-code.

Click the workspace switcher at the top left to change workspace.

---

## 3. Device: set up your laser

You do this once per laser. The settings are saved with the project.

![The Device card|331](../handbuch/bilder/05-geraet.png)

| Field | Meaning |
|---|---|
| **Profile** | a ready-made profile for common lasers (GRBL diode 300 × 200 and 400, Marlin 220, Smoothieware CO₂) or *Custom* |
| **Width / Height** | size of the work area in mm. The canvas shows exactly this area. |
| **Origin** | where the laser has its 0/0: *Lower left*, *Lower right*, *Upper left*, *Upper right* or *Centre*. The canvas rulers count from here. |
| **G-code dialect** | *GRBL*, *Marlin* or *Smoothieware* – see your laser's manual. Most diode lasers use GRBL. |
| **Max feed** | the highest speed the laser can move while lasering (mm/min) |
| **Rapid** | speed for travel moves with the laser off |
| **Max power (S)** | the S value that means 100 % power – usually 1000 on GRBL (see `$30` in the Terminal) |
| **Compact G-code** | leaves out repeated values; smaller files, same result |

> **Tip:** Not sure which values are right? Pick the profile closest to your laser and only adjust width and height.

---

## 4. Design: import and arrange artwork

### Importing

Drag a file onto the canvas or use *File → Open…*. You can open:

- **SVG** – vector graphics from Inkscape, Illustrator, Affinity, Fusion etc.
- **Images** – PNG, JPG, PGM (for photos and greyscale engravings)
- **LaserCraft projects** – `.lcproj`

![Empty canvas with the drop hint](../handbuch/bilder/06-leer.png)

#### The size of an SVG

Some SVGs give their size in pixels or not at all. LaserCraft then asks for the **Resolution (dpi)** the file was made with, and shows right away how big the artwork will be:

- **96** – standard (Inkscape, browsers, Affinity)
- **72** – Illustrator
- **90** – older Inkscape versions

![The "Import SVG" dialog|420](../handbuch/bilder/07-svg-dpi.png)

### The Browser

The **Browser** panel shows everything in the document as a tree:

- at the top, the project name,
- below it, one node per import (the file name),
- below that, the groups from the SVG and the individual shapes.

Each row starts with a colour swatch (the colour from the source file) and ends with an **eye**: clicking it hides or shows the shape on the canvas. Clicking a row selects the shape, clicking a node selects everything in it. Hold Shift or Cmd/Ctrl to extend the selection.

![The Browser with groups expanded](../handbuch/bilder/08-browser.png)

### Select, move, scale, rotate

On the canvas:

- **Click** a shape to select it; **Shift/Cmd-click** adds or removes.
- **Drag on empty space** to draw a selection rectangle.
- **Drag a selected shape** to move the whole selection.
- The **corners** of the selection frame scale it, the **round handle** at the top rotates it.

![Selection frame with handles](../handbuch/bilder/09-auswahl.png)

### Exact values: the Attributes panel

As soon as something is selected, **Attributes** appears. Type exact values there: **X**, **Y**, **Width**, **Height** (in mm), **Rotation** (°) and the **Layer**. Below: **Flip ↔ / ↕**, **Duplicate** and **Delete**.

![The Attributes panel|362](../handbuch/bilder/10-attribute.png)

> Every step can be undone with **Cmd/Ctrl + Z**.

---

## 5. Program: decide what the laser does

Here you decide, for each shape, *what* the laser does with it. LaserCraft calls this an **operation**.

![The Program workspace](../handbuch/bilder/11-programm.png)

### The four tools

The ribbon at the top holds the tools:

| Tool | What happens | Starting values |
|---|---|---|
| **Draw** | traces the lines at low power – a fine engraved line | 15 %, 1500 mm/min, 1 pass |
| **Fill** | fills closed shapes with closely spaced lines (area engraving) | 30 %, 3000 mm/min |
| **Cut** | traces the lines at full power several times until the material is cut through | 100 %, 200 mm/min, 3 passes |
| **Raster** | engraves an **image** line by line | 30 %, 3000 mm/min |

![The ribbon in the Program workspace|535](../handbuch/bilder/12-ribbon-programm.png)

### Creating an operation

1. Click a tool in the ribbon – its card with the settings opens on the left.
2. Select the shapes that belong to it, on the canvas or in the Browser. The **Select** field shows how many ("3 shapes"). While nothing is selected, the field has a blue outline and **OK** is disabled.
3. Adjust the values (see below).
4. **OK** – the operation now appears in the *Operations* list. **Cancel** discards it.

![The card of a new operation with a selection](../handbuch/bilder/13-operation-dialog.png)

While the card is open, all shapes that do *not* belong to it are shown half transparent – so you see at once what you are working on.

### The settings

**For all tools:**

| Field | Meaning |
|---|---|
| **Preset** | saved settings, e.g. "plywood 3 mm cut". *Save* stores the current values under a name, *Delete* removes a preset. |
| **Colour** | the operation's colour on the canvas and in the list, as `#rrggbb`. Each new operation gets a different one automatically. |
| **Power** | laser power in percent |
| **Speed** | feed rate in mm/min |
| **Passes** | how many times the laser traces the lines |

**Additionally for Fill:**

| Field | Meaning |
|---|---|
| **Spacing** | distance between fill lines in mm (smaller = denser, darker, slower) |
| **Angle** | direction of the fill lines |
| **Pattern** | *Lines* (always one direction) or *Zigzag* (back and forth, faster) |

**Additionally for Raster:**

| Field | Meaning |
|---|---|
| **Spacing** | line spacing in mm |
| **Dither** | *Threshold* (black/white above a **Level** of 0–255), *Floyd-Steinberg* (dot pattern, good for photos) or *Grayscale* (power follows brightness) |
| **Contrast / Brightness** | image adjustment before engraving |
| **Overscan** | how far the head travels past the image so it is up to speed before the first pixel |

### The Operations list

![The Operations panel|351](../handbuch/bilder/14-operationen.png)

Operations run **from top to bottom**. Rule of thumb: engrave first, cut last – otherwise the cut-out part may shift.

- **Click** selects an operation.
- **Double-click** opens it for editing.
- At the bottom of the panel: **Move up**, **Move down**, **Delete operation**.

On the canvas, shapes now have the colour of their operation. Shapes without an operation stay white (black in light mode) – so you can see what is still missing.

---

## 6. Laser: connect, check, run

![The Laser workspace](../handbuch/bilder/15-laser.png)

Here the ribbon holds **Simulate**, **Connection**, **Jog**, **Run** and **Terminal**.

### Simulate

Plays the job on the canvas, without the laser. Good for checking order and paths.

- **Play / Pause** and **Reset** at the bottom of the card
- the bar shows how far the simulation has got

![The Simulate card|364](../handbuch/bilder/16-simulieren.png)

### Connection

1. Connect the laser over USB and switch it on.
2. **Refresh ports**, then choose the **Port** (on a Mac something like `/dev/cu.usbserial-…`, on Windows `COM3` or similar).
3. **Baud rate** – almost always 115200 for GRBL.
4. **Connect**.

The card then shows the **State** (e.g. `Idle`) and **Position** of the laser head. At the bottom you see what the laser last reported; **Disconnect** ends the connection.

![The Connection card, connected|340](../handbuch/bilder/17-verbindung.png)

### Jog

Move the laser head by hand and set the origin.

- **Step** and **Speed** for each click
- arrows: **Back**, **Forward**, **Left**, **Right**
- **Home** runs to the limit switches (if your laser has them), **Unlock** clears a lock after an alarm
- **Go to origin** moves to where your artwork has its origin
- **Set origin here** makes the current head position the origin – this is how you decide where on the material the job goes
- **Reset origin** undoes that; **Origin offset** shows how far it has been moved

![The Jog card|425](../handbuch/bilder/18-verfahren.png)

### Run

![The Run card|470](../handbuch/bilder/19-ausfuehren.png)

The card shows the **Frame size** and **Estimated time** (e.g. "12 min. 05 sec."). Then, in this order:

1. **Frame** – the head travels once around the artwork with the laser off. You see whether it fits on the material.
2. **Dry run** – the whole job, but without the laser. Same paths, nothing burns.
3. **Send to laser** – the warning "The laser will fire. Check the work area first." appears. Only **Confirm: fire the laser** starts the job; **Cancel** takes it back.

While the job runs you see the progress, the current **Operation** and the **Remaining** time. **Pause** holds (**Resume** continues), **Stop** aborts and switches the laser off.

### Terminal

For advanced users: the Terminal shows in plain text what LaserCraft sends to the laser and what it answers. It appears on the right while a device is connected and can stay open during a job.

At the bottom you can type your own commands (e.g. `$$` lists all GRBL settings) and send them with Enter or **Send**. **Clear** empties the log.

![The Terminal panel|327](../handbuch/bilder/20-terminal.png)

---

## 7. No cable: jobs from an SD card

Many lasers can also run without a computer, e.g. from an SD card and an app like MKS. Handy when the laser lives outdoors or in the workshop.

The problem: a normal G-code file counts from the device origin. The laser then first travels to its origin or to the centre, instead of lasering where you placed the head.

That is what **File → Export G-code, start at laser head (SD card)…** is for:

![The File menu with the SD card export|418](../handbuch/bilder/21-sd-export.png)

1. Create the design and operations in LaserCraft as usual.
2. *File → Export G-code, start at laser head (SD card)…* and save the file to the SD card. LaserCraft remembers the folder for next time.
3. At the laser, move the head (with the app or by hand) to where the artwork's **origin** should be – with origin *Lower left*, that is the lower left corner of the artwork.
4. Start the file on the laser.

The job starts exactly at the head position. At the end, the file restores the laser's normal origin.

> **The normal G-code export** (*File → Export G-code…*) is for lasers with a fixed origin, or for other programs that process the file further.

---

## 8. Saving and opening projects

In the **File** menu:

| Entry | What happens |
|---|---|
| **New document** | new, empty tab |
| **Open…** | open an SVG, image or project |
| **Open recent** | the last 10 opened or saved projects; the full path is in the tooltip. *Clear list* tidies up. |
| **Save project** | saves to the file the project came from (asks for a location the first time) |
| **Save project as…** | always asks |
| **Export G-code…** | file for the laser |
| **Export G-code, start at laser head (SD card)…** | see [section 7](#7-no-cable-jobs-from-an-sd-card) |
| **Clear** | removes everything from the current document |

![The File menu with "Open recent"|655](../handbuch/bilder/22-datei-menue.png)

A project (`.lcproj`) holds the artwork, operations and device settings. LaserCraft remembers a separate last folder for opening, projects, G-code and the SD card.

---

## 9. Arranging panels

![A panel with its options menu open|448](../handbuch/bilder/23-panel-menue.png)

- The **arrow** in a panel's header collapses and expands it.
- The **menu (⋯)** in the header: *Left*, *Right*, *Floating* (move it freely), *Maximize*, *Close*.
- **View** in the app bar shows closed panels again.
- **Width:** drag the inner edge of a column – all panels in it share the width.
- **Height:** drag the gap between two panels to move height between them. Double-click the gap: both fit their content again.

Columns never scroll. When space runs short, the panels get smaller and their content scrolls. Header and footer (e.g. the buttons below the operations list) always stay visible.

---

## 10. Keyboard and mouse

| Action | Mac | Windows / Linux |
|---|---|---|
| Undo | Cmd + Z | Ctrl + Z |
| Redo | Cmd + Shift + Z | Ctrl + Shift + Z |
| Select all | Cmd + A | Ctrl + A |
| Delete selection (*Design* only) | Delete or ⌫ | Delete or Backspace |
| Extend selection | Shift- or Cmd-click | Shift- or Ctrl-click |

| Mouse | Effect |
|---|---|
| wheel / two-finger swipe / pinch | zoom around the pointer |
| drag with the right or middle button | pan the view |
| hold Space + drag | pan the view |
| **Fit** (app bar, right) | whole work area in the window |

---

## 11. Safety

- **Never leave the laser unattended.** Wood, cardboard and leather can catch fire.
- **Wear safety glasses** rated for your laser's wavelength – onlookers too.
- **Extraction or outdoors:** the smoke is harmful. **No PVC** or other chlorinated plastics.
- Trace the **Frame** before every job and clear the work area.
- LaserCraft asks once more before every real burn. **Stop** on the *Run* card switches the laser off immediately – it does not replace the emergency stop on the machine.

---

## 12. Troubleshooting

| Problem | Solution |
|---|---|
| **"No port found"** | Laser switched on? Is the USB cable a data cable? **Refresh ports**. On Windows you may need the CH340 driver. |
| **Connected, but state `Alarm`** | **Unlock** or **Home** on the *Jog* card. |
| **Artwork far too big or small** | Choose the right **Resolution (dpi)** when importing, or type width/height in *Attributes*. |
| **Laser moves but doesn't burn** | Was it a *Dry run* or *Frame*? Otherwise check **Max power (S)** in *Device* – it must match `$30`. |
| **Laser burns in the wrong place** | Check the **Origin** in *Device*; for SD cards use the *start at laser head* export. |
| **OK in the operation is greyed out** | Select shapes first – for *Raster* it must be an image, for the other tools vector shapes. |
| **Open recent: "File not found"** | The project was moved or deleted; the entry is removed from the list. |
| **macOS: "app can't be opened"** | System Settings → Privacy & Security → *Open Anyway*. |
| **Windows: SmartScreen warning** | *More info* → *Run anyway*. |
| **Windows: "VCRUNTIME140.dll was not found"** | The Visual C++ runtime is missing (only on brand-new systems). Install the official **Microsoft Visual C++ Redistributable (x64)** from Microsoft's website, then LaserCraft starts. Windows Update keeps the runtime current afterwards. |
