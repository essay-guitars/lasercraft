//! Machine profiles and material presets: small shareable files, same rules as projects.

use super::*;

/// Profiles and presets are versioned independently of projects.
const PROFILE_VERSION: u32 = 1;

/// A named set of operations for one material (power, feed, passes ...).
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub name: String,
    pub operations: Vec<Operation>,
}

#[derive(Serialize, Deserialize)]
struct MachineFile {
    version: u32,
    kind: String,
    name: String,
    machine: MachineDto,
}

#[derive(Serialize, Deserialize)]
struct PresetFile {
    version: u32,
    kind: String,
    name: String,
    operations: Vec<OperationDto>,
}

const MAX_NAME: usize = 200;

fn check_header(version: u32, kind: &str, expected: &str, name: &str) -> Result<(), ProjectError> {
    if version == 0 || version > PROFILE_VERSION {
        return Err(ProjectError::NewerVersion(version));
    }
    if kind != expected {
        return Err(malformed(format!(
            "expected a {expected} file, got '{kind}'"
        )));
    }
    if name.len() > MAX_NAME {
        return Err(ProjectError::TooLarge);
    }
    Ok(())
}

pub fn machine_to_string(name: &str, machine: &Machine) -> Result<String, ProjectError> {
    finite(&[
        machine.width_mm,
        machine.height_mm,
        machine.max_feed_mm_min,
        machine.rapid_mm_min,
    ])?;
    serde_json::to_string_pretty(&MachineFile {
        version: PROFILE_VERSION,
        kind: "machine".into(),
        name: name.into(),
        machine: machine_dto(machine),
    })
    .map_err(malformed)
}

/// Returns the profile's name and machine.
pub fn machine_from_str(text: &str) -> Result<(String, Machine), ProjectError> {
    if text.len() > MAX_BYTES {
        return Err(ProjectError::TooLarge);
    }
    let f: MachineFile = serde_json::from_str(text).map_err(malformed)?;
    check_header(f.version, &f.kind, "machine", &f.name)?;
    Ok((f.name, machine_from(f.machine)?))
}

pub fn preset_to_string(preset: &Preset) -> Result<String, ProjectError> {
    for o in &preset.operations {
        finite(&[
            o.power_percent,
            o.feed_mm_min,
            o.spacing_mm,
            o.angle_deg,
            o.overscan_mm,
            o.contrast,
            o.brightness,
        ])?;
    }
    serde_json::to_string_pretty(&PresetFile {
        version: PROFILE_VERSION,
        kind: "preset".into(),
        name: preset.name.clone(),
        operations: preset.operations.iter().map(operation_dto).collect(),
    })
    .map_err(malformed)
}

pub fn preset_from_str(text: &str) -> Result<Preset, ProjectError> {
    if text.len() > MAX_BYTES {
        return Err(ProjectError::TooLarge);
    }
    let f: PresetFile = serde_json::from_str(text).map_err(malformed)?;
    check_header(f.version, &f.kind, "preset", &f.name)?;
    if f.operations.len() > MAX_OPERATIONS {
        return Err(ProjectError::TooLarge);
    }
    Ok(Preset {
        name: f.name,
        operations: f
            .operations
            .into_iter()
            .map(operation_from)
            .collect::<Result<_, _>>()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn machine_profile_round_trips() {
        let m = Machine {
            width_mm: 300.0,
            height_mm: 200.0,
            s_max: 255,
            dialect: Dialect::Marlin,
            ..Machine::default()
        };
        let text = machine_to_string("Ortur", &m).unwrap_or_default();
        assert_eq!(machine_from_str(&text), Ok(("Ortur".to_string(), m)));
    }

    #[test]
    fn preset_round_trips() {
        let p = Preset {
            name: "Birke 3 mm".into(),
            operations: vec![Operation {
                power_percent: 80.0,
                feed_mm_min: 300.0,
                passes: 2,
                ..Operation::default()
            }],
        };
        let text = preset_to_string(&p).unwrap_or_default();
        assert_eq!(preset_from_str(&text), Ok(p));
    }

    #[test]
    fn wrong_kind_newer_version_and_garbage_are_refused() {
        let preset = preset_to_string(&Preset {
            name: "x".into(),
            operations: vec![],
        })
        .unwrap_or_default();
        assert!(machine_from_str(&preset).is_err());
        assert!(preset_from_str(&preset.replace("\"version\": 1", "\"version\": 99")).is_err());
        assert!(preset_from_str("{").is_err());
        let bad = preset.replace("\"operations\": []", r#""operations": [{"kind":"cut","power_percent":1e999,"feed_mm_min":1,"passes":1,"spacing_mm":1,"angle_deg":0,"bidirectional":true,"dither":{"mode":"grayscale"}}]"#);
        assert!(preset_from_str(&bad).is_err());
    }
}
