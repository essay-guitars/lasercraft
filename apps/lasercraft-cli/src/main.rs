//! `lasercraft-cli <input.svg> [--fill] [--power P] [--feed F] [--passes N]
//! [--spacing MM] [--angle DEG] [--dialect grbl|marlin|smoothieware] [-o out.gcode]`; prints the time estimate to stderr.

use engine::{Output, Session};
use std::process::ExitCode;

const USAGE: &str = "usage: lasercraft-cli <input.svg> [--fill] [--power P] [--feed F] [--passes N] [--spacing MM] [--angle DEG] [--dpi N] [--dialect grbl|marlin|smoothieware] [--save-project out.lcproj] [-o out.gcode]\n       lasercraft-cli --project <in.lcproj> [-o out.gcode]\n       lasercraft-cli --image <in.png|jpg|pgm> [--x MM] [--y MM] [--width MM] [--spacing MM] [--dither|--grayscale] [--overscan MM] [--compact] [--machine m.json|builtin:ID] [--preset p.json|builtin:ID] [--power P] [--feed F] [--passes N]";

fn text(s: &mut Session, id: &str, arg: Option<&str>) -> Result<String, String> {
    match s.run(id, arg).map_err(|e| e.to_string())? {
        Output::Text(t) => Ok(t),
        Output::None => Ok(String::new()),
    }
}

/// The SVG gives pixels or no size, so its real size depends on the resolution:
/// ask when a person is there, otherwise assume the standard 96 dpi and say so.
fn ask_dpi(s: &mut Session, svg: &str) -> Result<(), String> {
    use std::io::{BufRead, IsTerminal, Write};
    let info = s.inspect_svg(svg).map_err(|e| e.to_string())?;
    if !info.needs_dpi {
        return Ok(());
    }
    let at96 = format!("{:.3} x {:.3} mm", info.width_mm, info.height_mm);
    if !std::io::stdin().is_terminal() {
        eprintln!("warning: the SVG size depends on the resolution; assuming 96 dpi ({at96}); use --dpi to change");
        return Ok(());
    }
    eprintln!("The SVG gives its size in pixels or not at all. At 96 dpi it is {at96}.");
    loop {
        eprint!("Resolution in dpi [96] (Illustrator 72, old Inkscape 90): ");
        let _ = std::io::stderr().flush();
        let mut line = String::new();
        let read = std::io::stdin()
            .lock()
            .read_line(&mut line)
            .map_err(|e| e.to_string())?;
        let answer = if line.trim().is_empty() {
            "96"
        } else {
            line.trim()
        };
        match text(s, "import.dpi", Some(answer)) {
            Ok(_) => return Ok(()),
            Err(e) if read == 0 => return Err(e),
            Err(e) => eprintln!("{e}"),
        }
    }
}

fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let (mut input, mut output, mut fill) = (None, None, false);
    let (mut power, mut feed, mut passes) = ("50".to_string(), "600".to_string(), "1".to_string());
    let (mut image, mut mode) = (None, "");
    let (mut project_in, mut project_out, mut dpi) = (None, None, None);
    let (mut x, mut y, mut width) = ("0".to_string(), "0".to_string(), "50".to_string());
    let (mut dialect, mut machine_file, mut preset_file) = (None, None, None);
    let mut overscan = None;
    let mut compact = false;
    let (mut spacing, mut angle) = ("0.1".to_string(), "0".to_string());
    while let Some(a) = args.next() {
        let mut value = |name: &str| args.next().ok_or(format!("{name} needs a value"));
        match a.as_str() {
            "--fill" => fill = true,
            "--power" => power = value("--power")?,
            "--feed" => feed = value("--feed")?,
            "--passes" => passes = value("--passes")?,
            "--spacing" => spacing = value("--spacing")?,
            "--angle" => angle = value("--angle")?,
            "--dialect" => dialect = Some(value("--dialect")?),
            "--machine" => machine_file = Some(value("--machine")?),
            "--preset" => preset_file = Some(value("--preset")?),
            "--image" => image = Some(value("--image")?),
            "--dither" => mode = " dither",
            "--grayscale" => mode = " grayscale",
            "--compact" => compact = true,
            "--overscan" => overscan = Some(value("--overscan")?),
            "--x" => x = value("--x")?,
            "--y" => y = value("--y")?,
            "--width" => width = value("--width")?,
            "--dpi" => dpi = Some(value("--dpi")?),
            "--project" => project_in = Some(value("--project")?),
            "--save-project" => project_out = Some(value("--save-project")?),
            "-o" => output = Some(value("-o")?),
            _ if input.is_none() => input = Some(a),
            _ => return Err(format!("unexpected argument '{a}'")),
        }
    }
    let mut s = Session::default();
    if let Some(path) = project_in {
        let body = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
        text(&mut s, "project.import", Some(&body))?;
    } else if let Some(path) = image {
        let data = std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
        let num = |name: &str, v: &str| {
            v.parse::<f64>()
                .map_err(|_| format!("{name}: not a number"))
        };
        s.load_image(
            &data,
            num("--x", &x)?,
            num("--y", &y)?,
            num("--width", &width)?,
        )
        .map_err(|e| e.to_string())?;
        text(
            &mut s,
            "op.raster",
            Some(&format!(
                "{power} {feed} {passes} {spacing}{mode}{}",
                overscan
                    .map(|o| format!(" overscan {o}"))
                    .unwrap_or_default()
            )),
        )?;
    } else {
        let input = input.ok_or(USAGE)?;
        let svg = std::fs::read_to_string(&input).map_err(|e| format!("{input}: {e}"))?;
        match dpi {
            Some(d) => {
                text(&mut s, "import.dpi", Some(&d))?;
            }
            None => ask_dpi(&mut s, &svg)?,
        }
        let report = text(&mut s, "svg.import", Some(&svg))?;
        eprintln!("imported: {report}");
        if fill {
            text(
                &mut s,
                "op.fill",
                Some(&format!("{power} {feed} {passes} {spacing} {angle}")),
            )?;
        } else {
            text(&mut s, "op.cut", Some(&format!("{power} {feed} {passes}")))?;
        }
    }
    // The device profile and the material preset override the project; an explicit dialect wins over the profile.
    let read = |path: &str| std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"));
    if let Some(path) = machine_file {
        match path.strip_prefix("builtin:") {
            Some(id) => text(&mut s, "machine.builtin", Some(id))?,
            None => text(&mut s, "machine.import", Some(&read(&path)?))?,
        };
    }
    if let Some(path) = preset_file {
        match path.strip_prefix("builtin:") {
            Some(id) => text(&mut s, "preset.builtin", Some(id))?,
            None => text(&mut s, "preset.apply", Some(&read(&path)?))?,
        };
    }
    if compact {
        text(&mut s, "machine.compact", Some("on"))?;
    }
    if let Some(d) = dialect {
        text(&mut s, "machine.dialect", Some(&d))?;
    }
    if let Some(path) = project_out {
        project::save(std::path::Path::new(&path), &s.document).map_err(|e| e.to_string())?;
    }
    let gcode = text(&mut s, "gcode.export", None)?;
    let secs = text(&mut s, "gcode.estimate", None)?;
    eprintln!("estimated time: {secs} s");
    match output {
        Some(path) => std::fs::write(&path, gcode).map_err(|e| format!("{path}: {e}")),
        None => {
            print!("{gcode}");
            Ok(())
        }
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
