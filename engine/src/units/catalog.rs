//! The catalog: everything the engine can play, described for the screens.
use super::spec::{Catalog, Unit};
use super::specs;
use std::sync::OnceLock;

/// Every instrument and effect with its parameters, and the presets that ship with the program.
pub fn catalog() -> Catalog {
    let mut presets = super::presets::all();
    // The packs of recordings that were found when the program started are sounds like any other.
    presets.extend(crate::pack::presets());
    Catalog { units: units().to_vec(), groups: super::presets::groups(), presets }
}

/// The same list without the presets and without a copy: `compile` and `Remote` look parameters up here.
pub fn units() -> &'static [Unit] {
    static UNITS: OnceLock<Vec<Unit>> = OnceLock::new();
    UNITS.get_or_init(|| {
        let mut all = vec![specs::drum::unit(), specs::synth::unit(), specs::fm::unit()];
        all.extend(specs::keys::units());
        all.push(specs::multi::unit());
        all.extend(specs::fx::units());
        all
    })
}

pub fn unit(kind: &str) -> Option<&'static Unit> {
    units().iter().find(|u| u.kind == kind)
}

/// What every channel has besides its instrument, and every strip and slot besides its effect. They are not in the
/// catalog (the screens know them), but automations and `Remote::param` reach them by these names.
pub const VOLUME: &str = "volumeDb";
pub const PAN: &str = "pan";
pub const WIDTH: &str = "width";
pub const MIX: &str = "mix";
/// (min, max, default) of the fixed parameters, as the screens show them.
pub fn fixed(name: &str) -> Option<(f32, f32, f32)> {
    match name {
        VOLUME => Some((-60.0, 12.0, 0.0)),
        PAN => Some((-1.0, 1.0, 0.0)),
        WIDTH => Some((0.0, 2.0, 1.0)),
        MIX => Some((0.0, 1.0, 1.0)),
        _ => None,
    }
}
