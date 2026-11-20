//! Profiles and presets that ship with the program. They are ordinary files, embedded; the same
//! reader that loads a user's file loads them. Both lists stay sorted by id (`cargo xtask lists`).
//! Presets are starting points: power and feed depend on the individual laser, so test on scrap.

use super::{machine_from_str, preset_from_str, Machine, Preset, ProjectError};

const MACHINES: &[(&str, &str)] = &[
    (
        "grbl-diode-300x200",
        include_str!("../data/machines/grbl-diode-300x200.json"),
    ),
    (
        "grbl-diode-400",
        include_str!("../data/machines/grbl-diode-400.json"),
    ),
    (
        "marlin-220",
        include_str!("../data/machines/marlin-220.json"),
    ),
    (
        "smoothieware-co2-300x200",
        include_str!("../data/machines/smoothieware-co2-300x200.json"),
    ),
];

const PRESETS: &[(&str, &str)] = &[
    (
        "cardboard-2mm-cut",
        include_str!("../data/presets/cardboard-2mm-cut.json"),
    ),
    (
        "leather-engrave",
        include_str!("../data/presets/leather-engrave.json"),
    ),
    (
        "plywood-3mm-cut",
        include_str!("../data/presets/plywood-3mm-cut.json"),
    ),
    (
        "wood-engrave",
        include_str!("../data/presets/wood-engrave.json"),
    ),
];

fn unknown(kind: &str, id: &str) -> ProjectError {
    ProjectError::Malformed(format!("no built-in {kind} '{id}'"))
}

/// The ids of the built-in machine profiles.
pub fn builtin_machine_ids() -> Vec<&'static str> {
    MACHINES.iter().map(|(id, _)| *id).collect()
}

/// The ids of the built-in material presets.
pub fn builtin_preset_ids() -> Vec<&'static str> {
    PRESETS.iter().map(|(id, _)| *id).collect()
}

pub fn builtin_machine(id: &str) -> Result<(String, Machine), ProjectError> {
    let (_, text) = MACHINES
        .iter()
        .find(|(i, _)| *i == id)
        .ok_or_else(|| unknown("machine", id))?;
    machine_from_str(text)
}

pub fn builtin_preset(id: &str) -> Result<Preset, ProjectError> {
    let (_, text) = PRESETS
        .iter()
        .find(|(i, _)| *i == id)
        .ok_or_else(|| unknown("preset", id))?;
    preset_from_str(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_builtin_loads_and_the_lists_are_sorted() {
        assert!(MACHINES.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(PRESETS.windows(2).all(|w| w[0].0 < w[1].0));
        for id in builtin_machine_ids() {
            assert!(builtin_machine(id).is_ok(), "{id}");
        }
        for id in builtin_preset_ids() {
            let p = builtin_preset(id);
            assert!(p.as_ref().is_ok_and(|p| !p.operations.is_empty()), "{id}");
        }
        assert!(builtin_machine("nope").is_err());
    }

    #[test]
    fn presets_fit_the_smallest_builtin_machine_limits() {
        let min_feed = builtin_machine_ids()
            .into_iter()
            .filter_map(|id| builtin_machine(id).ok())
            .map(|(_, m)| m.max_feed_mm_min)
            .fold(f64::INFINITY, f64::min);
        for id in builtin_preset_ids() {
            for o in builtin_preset(id).map(|p| p.operations).unwrap_or_default() {
                assert!(
                    o.feed_mm_min <= min_feed && o.power_percent <= 100.0,
                    "{id}"
                );
            }
        }
    }
}
