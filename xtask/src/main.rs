//! Repository checks. `cargo xtask layers | skills | ui-containers | lists | ci`; `cargo xtask dist`
//! builds the desktop app for handing out.

mod dist;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::{exit, Command};

/// Crate -> layer. A layered crate may depend only on a strictly lower layer or on a shared crate.
const LAYERS: &[(&str, u32)] = &[
    ("geom2d", 0),
    ("import", 1),
    ("toolpath", 1),
    ("doc", 2),
    ("grbl", 3),
    ("io", 3),
    ("serial", 4),
    ("project", 3),
    ("engine", 4),
    ("ui-egui", 5),
    ("lasercraft", 6),
    ("lasercraft-cli", 6),
];

/// Crates any layer may use. They may depend only on other shared crates.
const SHARED: &[&str] = &["theme", "ui-kit", "ui-text", "viewport2d"];

fn path_deps(manifest: &str) -> Vec<String> {
    manifest
        .lines()
        .filter(|l| l.contains("path = "))
        .filter_map(|l| l.split('=').next())
        .map(|n| n.trim().to_string())
        .collect()
}

fn manifest_of(name: &str) -> Option<String> {
    for dir in ["crates", "apps"] {
        if let Ok(s) = fs::read_to_string(Path::new(dir).join(name).join("Cargo.toml")) {
            return Some(s);
        }
    }
    None
}

fn layers() -> Vec<String> {
    let table: BTreeMap<&str, u32> = LAYERS.iter().copied().collect();
    let mut errors = Vec::new();
    for (name, layer) in &table {
        let Some(manifest) = manifest_of(name) else {
            errors.push(format!("{name}: no Cargo.toml found"));
            continue;
        };
        for dep in path_deps(&manifest) {
            if SHARED.contains(&dep.as_str()) {
                continue;
            }
            match table.get(dep.as_str()) {
                None => errors.push(format!(
                    "{name}: depends on {dep}, which has no row in LAYERS"
                )),
                Some(d) if d >= layer => errors.push(format!(
                    "{name} (L{layer}) depends on {dep} (L{d}): only downward"
                )),
                _ => {}
            }
        }
    }
    errors
}

/// Every skill folder is listed in AGENTS.md and has a SKILL.md with a name and a description.
fn skills() -> Vec<String> {
    let mut errors = Vec::new();
    let agents = fs::read_to_string("AGENTS.md").unwrap_or_default();
    let Ok(entries) = fs::read_dir("skills") else {
        return vec!["skills/ is missing".to_string()];
    };
    for entry in entries.flatten() {
        if !entry.path().is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let skill = fs::read_to_string(entry.path().join("SKILL.md")).unwrap_or_default();
        if !skill.contains(&format!("name: {name}")) || !skill.contains("description:") {
            errors.push(format!(
                "skills/{name}/SKILL.md lacks a matching name or a description"
            ));
        }
        if !agents.contains(&format!("skills/{name}/SKILL.md")) {
            errors.push(format!(
                "AGENTS.md does not route to skills/{name}/SKILL.md"
            ));
        }
    }
    errors
}

/// Rust sources of the UI feature code: the front end and the app hosts.
const UI_DIRS: &[&str] = &["crates/ui-egui/src", "apps/lasercraft/src"];

fn rust_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn ui_sources() -> Vec<(String, String)> {
    let mut files = Vec::new();
    for dir in UI_DIRS {
        rust_files(Path::new(dir), &mut files);
    }
    files.sort();
    files
        .into_iter()
        .map(|f| {
            let text = fs::read_to_string(&f).unwrap_or_default();
            (f.display().to_string(), text)
        })
        .collect()
}

/// Feature code draws containers and colours only through `ui-kit` and `theme`.
fn ui_containers() -> Vec<String> {
    const FORBIDDEN: &[&str] = &[
        "egui::Window",
        "egui::Frame",
        "egui::Area",
        "egui::Panel",
        "egui::CentralPanel",
        "Color32::from_",
        "Color32::BLACK",
        "Color32::RED",
        "Color32::GREEN",
        "Color32::BLUE",
        "Color32::GRAY",
    ];
    let mut errors = Vec::new();
    for (file, text) in ui_sources() {
        for (n, line) in text.lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            for word in FORBIDDEN {
                if line.contains(word) {
                    errors.push(format!(
                        "{file}:{}: `{word}` belongs in ui-kit or theme",
                        n + 1
                    ));
                }
            }
        }
    }
    errors
}

/// The keys of the text catalog, in file order.
fn catalog_keys() -> Vec<String> {
    let text = fs::read_to_string("crates/ui-text/src/lib.rs").unwrap_or_default();
    let body = text.split("const CATALOG").nth(1).unwrap_or_default();
    let body = body.split("];").next().unwrap_or_default();
    body.lines()
        .filter_map(|l| l.trim_start().strip_prefix("(\""))
        .filter_map(|l| l.split('"').next())
        .map(str::to_string)
        .collect()
}

/// The literal keys of every `t("...")` call in `text`.
fn text_calls(text: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let bytes = text.as_bytes();
    let mut from = 0;
    while let Some(i) = text[from..].find("t(\"") {
        let at = from + i;
        let before = at.checked_sub(1).and_then(|b| bytes.get(b)).copied();
        let start = at + 3;
        from = start;
        if before.is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_') {
            continue;
        }
        if let Some(len) = text[start..].find('"') {
            keys.push(text[start..start + len].to_string());
        }
    }
    keys
}

/// The catalog is sorted and without duplicates; every key used in the UI exists and every key is used.
fn lists() -> Vec<String> {
    let mut errors = Vec::new();
    let keys = catalog_keys();
    if keys.is_empty() {
        return vec!["crates/ui-text/src/lib.rs: no catalog found".to_string()];
    }
    for pair in keys.windows(2) {
        if pair[0] >= pair[1] {
            errors.push(format!(
                "catalog: `{}` must come before `{}` (sorted, no duplicates)",
                pair[1], pair[0]
            ));
        }
    }
    let sources = ui_sources();
    for (file, text) in &sources {
        for key in text_calls(text) {
            if !keys.contains(&key) {
                errors.push(format!("{file}: text key `{key}` is not in the catalog"));
            }
        }
    }
    for key in &keys {
        let quoted = format!("\"{key}\"");
        if !sources.iter().any(|(_, text)| text.contains(&quoted)) {
            errors.push(format!("catalog: `{key}` is not used by the UI"));
        }
    }
    errors
}

fn cargo(args: &[&str]) -> bool {
    Command::new("cargo")
        .args(args)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// The workspace builds for the browser. Skipped, loudly, where the target is not installed.
fn wasm() -> bool {
    let lib = Command::new("rustc")
        .args([
            "--print",
            "target-libdir",
            "--target",
            "wasm32-unknown-unknown",
        ])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .unwrap_or_default();
    if !std::path::Path::new(lib.trim()).is_dir() {
        eprintln!("wasm: SKIPPED, the wasm32-unknown-unknown target is not installed");
        return true;
    }
    cargo(&[
        "check",
        "--workspace",
        "--exclude",
        "lasercraft-cli",
        "--exclude",
        "xtask",
        "--target",
        "wasm32-unknown-unknown",
    ])
}

fn report(name: &str, errors: Vec<String>) -> bool {
    for e in &errors {
        eprintln!("{name}: {e}");
    }
    errors.is_empty()
}

fn main() {
    let cmd = std::env::args().nth(1).unwrap_or_default();
    let ok = match cmd.as_str() {
        "layers" => report("layers", layers()),
        "skills" => report("skills", skills()),
        "ui-containers" => report("ui-containers", ui_containers()),
        "lists" => report("lists", lists()),
        "wasm" => wasm(),
        "dist" => dist::dist(),
        "ci" => {
            report("layers", layers())
                & report("skills", skills())
                & report("ui-containers", ui_containers())
                & report("lists", lists())
                & wasm()
                & cargo(&["fmt", "--all", "--check"])
                & cargo(&[
                    "clippy",
                    "--workspace",
                    "--all-targets",
                    "--",
                    "-D",
                    "warnings",
                ])
                & cargo(&["test", "--workspace"])
        }
        _ => {
            eprintln!("usage: cargo xtask <layers|skills|ui-containers|lists|wasm|ci|dist>");
            false
        }
    };
    if !ok {
        exit(1);
    }
}
