//! The text catalog: every label the UI shows is looked up by key, never written inline.
//! `CATALOG` stays sorted by key (`cargo xtask lists`) and every entry has an English and a German text.

/// Key, English, German.
const CATALOG: &[(&str, &str, &str)] = &[
    ("app.title", "LaserCraft", "LaserCraft"),
    ("canvas.fit", "Fit", "Einpassen"),
    ("canvas.hint", "Drop an SVG, image or project file here", "SVG, Bild oder Projektdatei hier ablegen"),
    ("device.connection", "Connection", "Verbindung"),
    ("device.jog", "Jog", "Verfahren"),
    ("device.run", "Run", "Ausführen"),
    ("device.simulate", "Simulate", "Simulieren"),
    ("device.terminal", "Terminal", "Terminal"),
    ("device.title", "Device", "Gerät"),
    ("dialect.grbl", "GRBL", "GRBL"),
    ("dialect.marlin", "Marlin", "Marlin"),
    ("dialect.smoothieware", "Smoothieware", "Smoothieware"),
    ("dialog.apply", "OK", "OK"),
    ("dialog.cancel", "Cancel", "Abbrechen"),
    ("dialog.import_svg", "Import SVG", "SVG importieren"),
    ("dialog.ok", "Import", "Importieren"),
    ("doc.clear", "Clear", "Leeren"),
    ("doc.empty", "Nothing imported yet", "Noch nichts importiert"),
    ("doc.image", "Image", "Bild"),
    ("doc.imported", "Imported", "Importiert"),
    ("doc.untitled", "Untitled", "Unbenannt"),
    ("dpi.explain", "This SVG gives its size in pixels or not at all, so its real size depends on the resolution.", "Diese SVG gibt ihre Größe in Pixeln oder gar nicht an, daher hängt die tatsächliche Größe von der Auflösung ab."),
    ("dpi.label", "Resolution (dpi)", "Auflösung (dpi)"),
    ("dpi.presets", "96 standard, 72 Illustrator, 90 old Inkscape", "96 Standard, 72 Illustrator, 90 altes Inkscape"),
    ("dpi.result", "Size at this resolution", "Größe bei dieser Auflösung"),
    ("edit.redo", "Redo", "Wiederholen"),
    ("edit.undo", "Undo", "Rückgängig"),
    ("file.export_gcode", "Export G-code…", "G-Code exportieren…"),
    (
        "file.export_gcode_here",
        "Export G-code, start at laser head (SD card)…",
        "G-Code exportieren, Start am Laserkopf (SD-Karte)…",
    ),
    ("file.new", "New document", "Neues Dokument"),
    ("file.open", "Open…", "Öffnen…"),
    ("file.recent", "Open recent", "Zuletzt geöffnet"),
    ("file.recent_clear", "Clear list", "Liste leeren"),
    ("file.recent_gone", "File not found", "Datei nicht gefunden"),
    ("file.recent_none", "No recent projects", "Keine zuletzt geöffneten Projekte"),
    ("file.save_project", "Save project", "Projekt speichern"),
    ("file.save_project_as", "Save project as…", "Projekt speichern unter…"),
    ("group.selected", "items selected", "Objekte ausgewählt"),
    ("item.delete", "Delete", "Löschen"),
    ("item.duplicate", "Duplicate", "Duplizieren"),
    ("item.flip_x", "Flip ↔", "Spiegeln ↔"),
    ("item.flip_y", "Flip ↕", "Spiegeln ↕"),
    ("item.height", "Height (mm)", "Höhe (mm)"),
    ("item.layer", "Layer", "Ebene"),
    ("item.rotation", "Rotation (°)", "Drehung (°)"),
    ("item.width", "Width (mm)", "Breite (mm)"),
    ("item.x", "X (mm)", "X (mm)"),
    ("item.y", "Y (mm)", "Y (mm)"),
    ("jog.down", "Forward", "Vor"),
    ("jog.feed", "Speed", "Geschwindigkeit"),
    ("jog.home", "Home", "Referenzfahrt"),
    ("jog.left", "Left", "Links"),
    ("jog.right", "Right", "Rechts"),
    ("jog.step", "Step", "Schrittweite"),
    ("jog.unlock", "Unlock", "Entsperren"),
    ("jog.up", "Back", "Zurück"),
    ("language.other", "Deutsch", "English"),
    ("link.baud", "Baud rate", "Baudrate"),
    ("link.connect", "Connect", "Verbinden"),
    ("link.disconnect", "Disconnect", "Trennen"),
    ("link.no_ports", "No port found", "Kein Port gefunden"),
    ("link.port", "Port", "Port"),
    ("link.position", "Position", "Position"),
    ("link.refresh", "Refresh ports", "Ports aktualisieren"),
    ("link.state", "State", "Zustand"),
    ("machine.compact", "Compact G-code", "Kompakter G-Code"),
    ("machine.custom", "Custom", "Benutzerdefiniert"),
    ("machine.dialect", "G-code dialect", "G-Code-Dialekt"),
    ("machine.height", "Height", "Höhe"),
    ("machine.max_feed", "Max feed", "Max. Vorschub"),
    ("machine.origin", "Origin", "Nullpunkt"),
    ("machine.profile", "Profile", "Profil"),
    ("machine.rapid", "Rapid", "Eilgang"),
    ("machine.s_max", "Max power (S)", "Max. Leistung (S)"),
    ("machine.title", "Device", "Gerät"),
    ("machine.width", "Width", "Breite"),
    ("menu.file", "File", "Datei"),
    ("menu.view", "View", "Ansicht"),
    ("op.angle", "Angle", "Winkel"),
    ("op.brightness", "Brightness", "Helligkeit"),
    ("op.colour", "Colour", "Farbe"),
    ("op.contrast", "Contrast", "Kontrast"),
    ("op.delete", "Delete operation", "Operation löschen"),
    ("op.dither", "Dither", "Rasterung"),
    ("op.dither.floyd", "Floyd-Steinberg", "Floyd-Steinberg"),
    ("op.dither.grayscale", "Grayscale", "Graustufen"),
    ("op.dither.threshold", "Threshold", "Schwellwert"),
    ("op.down", "Move down", "Nach unten"),
    ("op.empty", "No operations yet. Pick a tool above and select shapes.", "Noch keine Operationen. Wähle oben ein Werkzeug und markiere Formen."),
    ("op.images", "images", "Bilder"),
    ("op.level", "Level", "Stufe"),
    ("op.overscan", "Overscan", "Überlauf"),
    ("op.passes", "Passes", "Durchläufe"),
    ("op.pattern", "Pattern", "Muster"),
    ("op.pattern.lines", "Lines", "Linien"),
    ("op.pattern.zigzag", "Zigzag", "Zickzack"),
    ("op.power", "Power", "Leistung"),
    ("op.select", "Select", "Auswahl"),
    ("op.shapes", "shapes", "Formen"),
    ("op.spacing", "Spacing", "Abstand"),
    ("op.speed", "Speed", "Geschwindigkeit"),
    ("op.up", "Move up", "Nach oben"),
    ("origin.centre", "Centre", "Mitte"),
    ("origin.clear", "Reset origin", "Nullpunkt zurücksetzen"),
    ("origin.go", "Go to origin", "Zum Nullpunkt"),
    ("origin.lower_left", "Lower left", "Unten links"),
    ("origin.lower_right", "Lower right", "Unten rechts"),
    ("origin.offset", "Origin offset", "Nullpunkt-Versatz"),
    ("origin.set", "Set origin here", "Nullpunkt hier setzen"),
    ("origin.upper_left", "Upper left", "Oben links"),
    ("origin.upper_right", "Upper right", "Oben rechts"),
    ("panel.attributes", "Attributes", "Attribute"),
    ("panel.browser", "Browser", "Browser"),
    ("panel.close", "Close panel", "Panel schließen"),
    ("panel.collapse", "Collapse panel", "Panel einklappen"),
    ("panel.expand", "Expand panel", "Panel ausklappen"),
    ("panel.floating", "Floating", "Schwebend"),
    ("panel.left", "Left", "Links"),
    ("panel.maximize", "Maximize", "Maximieren"),
    ("panel.more", "Panel options", "Panel-Optionen"),
    ("panel.operations", "Operations", "Operationen"),
    ("panel.resize", "Resize panel", "Panelgröße ändern"),
    ("panel.restore", "Restore size", "Größe wiederherstellen"),
    ("panel.right", "Right", "Rechts"),
    ("preset.default", "Default", "Standard"),
    ("preset.delete", "Delete", "Löschen"),
    ("preset.name", "Name", "Name"),
    ("preset.save", "Save", "Speichern"),
    ("preset.title", "Preset", "Preset"),
    ("program.create", "Operation", "Operation"),
    ("run.cancel", "Cancel", "Abbrechen"),
    ("run.confirm", "Confirm: fire the laser", "Bestätigen: Laser auslösen"),
    ("run.connect", "Connect the machine first.", "Verbinde zuerst die Maschine."),
    ("run.dry", "Dry run", "Trockenlauf"),
    ("run.estimate", "Estimated time", "Geschätzte Dauer"),
    ("run.frame", "Frame", "Rahmen"),
    ("run.frame_size", "Frame size", "Rahmen-Größe"),
    ("run.operation", "Operation", "Operation"),
    ("run.pause", "Pause", "Pause"),
    ("run.remaining", "Remaining", "Restzeit"),
    ("run.resume", "Resume", "Fortsetzen"),
    ("run.send", "Send to laser", "An Laser senden"),
    ("run.stop", "Stop", "Stopp"),
    ("run.warn", "The laser will fire. Check the work area first.", "Der Laser wird feuern. Prüfe zuerst den Arbeitsbereich."),
    ("sim.pause", "Pause", "Pause"),
    ("sim.play", "Play", "Start"),
    ("sim.reset", "Reset", "Zurücksetzen"),
    ("status.ready", "Ready", "Bereit"),
    ("status.saved", "Saved", "Gespeichert"),
    ("tab.close", "Close document", "Dokument schließen"),
    ("terminal.busy", "A job is running; commands can be sent again when it ends.", "Ein Job läuft; Befehle gehen wieder, wenn er fertig ist."),
    ("terminal.clear", "Clear", "Leeren"),
    ("terminal.hint", "G-code or $ command, Enter sends", "G-Code oder $-Befehl, Enter sendet"),
    ("terminal.send", "Send", "Senden"),
    ("theme.dark", "Dark", "Dunkel"),
    ("theme.light", "Light", "Hell"),
    ("time.hours", "h", "Std."),
    ("time.minutes", "min.", "Min."),
    ("time.seconds", "sec.", "Sek."),
    ("tool.cut", "Cut", "Schneiden"),
    ("tool.draw", "Draw", "Zeichnen"),
    ("tool.fill", "Fill", "Füllen"),
    ("tool.raster", "Raster", "Rastern"),
    ("view.toggle", "Show or hide", "Ein- oder ausblenden"),
    ("workspace.design", "Design", "Design"),
    ("workspace.design.detail", "Import, arrange and inspect the artwork", "Grafik importieren, anordnen und prüfen"),
    ("workspace.label", "Workspace", "Arbeitsbereich"),
    ("workspace.laser", "Laser", "Laser"),
    ("workspace.laser.detail", "Connect the device, position and run the job", "Gerät verbinden, positionieren und Auftrag ausführen"),
    ("workspace.machine", "Device", "Gerät"),
    ("workspace.machine.detail", "The laser: work area, origin, G-code dialect and limits", "Der Laser: Arbeitsbereich, Nullpunkt, G-Code-Dialekt und Grenzen"),
    ("workspace.program", "Program", "Programm"),
    ("workspace.program.detail", "Operations, tasks and G-code", "Operationen, Aufgaben und G-Code"),
];

use std::sync::atomic::{AtomicBool, Ordering};

static GERMAN: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English,
    German,
}

/// Choose the language every later `t` call answers in.
pub fn set_language(language: Language) {
    GERMAN.store(language == Language::German, Ordering::Relaxed);
}

pub fn language() -> Language {
    if GERMAN.load(Ordering::Relaxed) {
        Language::German
    } else {
        Language::English
    }
}

/// The language a locale tag such as `de-DE`, `de_AT.UTF-8` or `en-US` asks for; English unless it
/// is German.
pub fn language_of(tag: &str) -> Language {
    let tag = tag.trim().to_ascii_lowercase();
    if tag == "de" || tag.starts_with("de-") || tag.starts_with("de_") {
        Language::German
    } else {
        Language::English
    }
}

/// The text for `key` in the current language. An unknown key shows itself, so a gap is visible and
/// nothing crashes.
pub fn t(key: &str) -> &str {
    text(language(), key)
}

fn text(language: Language, key: &str) -> &str {
    match CATALOG.binary_search_by(|(k, _, _)| (*k).cmp(key)) {
        Ok(i) => match language {
            Language::English => CATALOG[i].1,
            Language::German => CATALOG[i].2,
        },
        Err(_) => key,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_sorted_unique_and_filled() {
        assert!(CATALOG.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(CATALOG
            .iter()
            .all(|(_, en, de)| !en.is_empty() && !de.is_empty()));
    }

    #[test]
    fn unknown_keys_show_themselves() {
        assert_eq!(text(Language::English, "panel.operations"), "Operations");
        assert_eq!(text(Language::German, "panel.operations"), "Operationen");
        assert_eq!(text(Language::German, "no.such.key"), "no.such.key");
    }

    #[test]
    fn locale_tags_pick_the_language() {
        assert_eq!(language_of("de-DE"), Language::German);
        assert_eq!(language_of("de_AT.UTF-8"), Language::German);
        assert_eq!(language_of("en-US"), Language::English);
        assert_eq!(language_of("deu"), Language::English);
    }
}
