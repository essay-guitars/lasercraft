//! `cargo xtask dist`: the desktop app, ready to hand out, in `target/dist`.
//!
//! - macOS (only when run on a Mac): `LaserCraft.app` for Apple Silicon and, when the
//!   `x86_64-apple-darwin` target is installed, Intel too (one universal binary), signed ad hoc and
//!   zipped.
//! - Windows: `lasercraft.exe`, cross-built with `cargo-xwin` when it and the
//!   `x86_64-pc-windows-msvc` target are installed; otherwise skipped with a hint.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const NAME: &str = "LaserCraft";
const BUNDLE_ID: &str = "org.lasercraft.LaserCraft";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const ICON: &str = "crates/ui-kit/assets/icon.png";
const MAC_ARM: &str = "aarch64-apple-darwin";
const MAC_INTEL: &str = "x86_64-apple-darwin";
const WINDOWS: &str = "x86_64-pc-windows-msvc";

/// Run a program; a failure to start counts as a failure.
fn run(program: &str, args: &[&str]) -> Result<(), String> {
    let status = Command::new(program)
        .args(args)
        .status()
        .map_err(|e| format!("{program}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program} {} failed ({status})", args.join(" ")))
    }
}

/// Whether the standard library for `target` is installed.
fn has_target(target: &str) -> bool {
    Command::new("rustc")
        .args(["--print", "target-libdir", "--target", target])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .is_some_and(|lib| Path::new(lib.trim()).is_dir())
}

fn build(target: &str) -> Result<PathBuf, String> {
    run(
        "cargo",
        &["build", "--release", "-p", "lasercraft", "--target", target],
    )?;
    Ok(PathBuf::from(format!("target/{target}/release/lasercraft")))
}

fn text(p: &Path) -> Result<&str, String> {
    p.to_str()
        .ok_or_else(|| format!("{}: path is not UTF-8", p.display()))
}

fn write(path: &Path, contents: &str) -> Result<(), String> {
    fs::write(path, contents).map_err(|e| format!("{}: {e}", path.display()))
}

fn info_plist() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>{NAME}</string>
    <key>CFBundleDisplayName</key><string>{NAME}</string>
    <key>CFBundleIdentifier</key><string>{BUNDLE_ID}</string>
    <key>CFBundleVersion</key><string>{VERSION}</string>
    <key>CFBundleShortVersionString</key><string>{VERSION}</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleExecutable</key><string>lasercraft</string>
    <key>CFBundleIconFile</key><string>{NAME}</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
"#
    )
}

/// The icon in every size macOS asks for, from the 1024 px app icon.
fn icns(work: &Path, out: &Path) -> Result<(), String> {
    let set = work.join(format!("{NAME}.iconset"));
    fs::create_dir_all(&set).map_err(|e| format!("{}: {e}", set.display()))?;
    for (side, file) in [
        (16, "icon_16x16.png"),
        (32, "icon_16x16@2x.png"),
        (32, "icon_32x32.png"),
        (64, "icon_32x32@2x.png"),
        (128, "icon_128x128.png"),
        (256, "icon_128x128@2x.png"),
        (256, "icon_256x256.png"),
        (512, "icon_256x256@2x.png"),
        (512, "icon_512x512.png"),
        (1024, "icon_512x512@2x.png"),
    ] {
        let side = side.to_string();
        let to = set.join(file);
        let quiet = Command::new("sips")
            .args(["-z", &side, &side, ICON, "--out", text(&to)?])
            .output()
            .map_err(|e| format!("sips: {e}"))?;
        if !quiet.status.success() {
            return Err(format!("sips could not scale the icon to {side} px"));
        }
    }
    run("iconutil", &["-c", "icns", text(&set)?, "-o", text(out)?])
}

fn mac(dist: &Path) -> Result<(), String> {
    let arm = build(MAC_ARM)?;
    let intel = if has_target(MAC_INTEL) {
        Some(build(MAC_INTEL)?)
    } else {
        eprintln!("dist: Apple Silicon only; for Intel Macs too: rustup target add {MAC_INTEL}");
        None
    };

    let app = dist.join(format!("{NAME}.app"));
    if app.exists() {
        fs::remove_dir_all(&app).map_err(|e| format!("{}: {e}", app.display()))?;
    }
    let contents = app.join("Contents");
    let macos = contents.join("MacOS");
    let resources = contents.join("Resources");
    for dir in [&macos, &resources] {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let binary = macos.join("lasercraft");
    match &intel {
        Some(intel) => run(
            "lipo",
            &[
                "-create",
                text(&arm)?,
                text(intel)?,
                "-output",
                text(&binary)?,
            ],
        )?,
        None => {
            fs::copy(&arm, &binary).map_err(|e| format!("{}: {e}", binary.display()))?;
        }
    }
    write(&contents.join("Info.plist"), &info_plist())?;
    let work = dist.join("work");
    icns(&work, &resources.join(format!("{NAME}.icns")))?;
    let _ = fs::remove_dir_all(&work);
    // Ad hoc: no developer account, but a sealed bundle that Apple Silicon will start.
    run(
        "codesign",
        &["--force", "--deep", "--sign", "-", text(&app)?],
    )?;

    let zip = dist.join(format!("{NAME}-{VERSION}-macos.zip"));
    if zip.exists() {
        fs::remove_file(&zip).map_err(|e| format!("{}: {e}", zip.display()))?;
    }
    run(
        "ditto",
        &["-c", "-k", "--keepParent", text(&app)?, text(&zip)?],
    )?;
    eprintln!("dist: {}", app.display());
    eprintln!("dist: {}", zip.display());
    Ok(())
}

fn windows(dist: &Path) -> Result<(), String> {
    let xwin = Command::new("cargo")
        .args(["xwin", "--version"])
        .output()
        .is_ok_and(|o| o.status.success());
    if !xwin || !has_target(WINDOWS) {
        eprintln!(
            "dist: Windows SKIPPED; to build it: cargo install cargo-xwin --locked && rustup target add {WINDOWS}"
        );
        return Ok(());
    }
    run(
        "cargo",
        &[
            "xwin",
            "build",
            "--release",
            "-p",
            "lasercraft",
            "--target",
            WINDOWS,
        ],
    )?;
    let exe = dist.join(format!("{NAME}-{VERSION}-windows.exe"));
    let built = format!("target/{WINDOWS}/release/lasercraft.exe");
    fs::copy(&built, &exe).map_err(|e| format!("{built}: {e}"))?;
    eprintln!("dist: {}", exe.display());
    Ok(())
}

pub fn dist() -> bool {
    let dist = PathBuf::from("target/dist");
    if let Err(e) = fs::create_dir_all(&dist) {
        eprintln!("dist: {}: {e}", dist.display());
        return false;
    }
    let mut ok = true;
    if cfg!(target_os = "macos") {
        if let Err(e) = mac(&dist) {
            eprintln!("dist: macOS: {e}");
            ok = false;
        }
    } else {
        eprintln!("dist: macOS SKIPPED, the app bundle can only be built on a Mac");
    }
    if let Err(e) = windows(&dist) {
        eprintln!("dist: Windows: {e}");
        ok = false;
    }
    ok
}
