//! The parameters of `drum`: one voice with a model. The knobs are the same for every model and stand in the middle
//! for the sound as it was designed, so that choosing a model alone already gives a good drum.
use crate::units::spec::{text, Unit};

pub const KICK: usize = 0;
pub const K808: usize = 1;
pub const SNARE: usize = 2;
pub const CLAP: usize = 3;
pub const RIM: usize = 4;
pub const CLOSED_HAT: usize = 5;
pub const OPEN_HAT: usize = 6;
pub const RIDE: usize = 7;
pub const CRASH: usize = 8;
pub const TOM: usize = 9;
pub const SHAKER: usize = 10;
pub const COWBELL: usize = 11;
pub const CONGA: usize = 12;
pub const TICK: usize = 13;
pub const METAL: usize = 14;
pub const IMPACT: usize = 15;
pub const RISER: usize = 16;
pub const GUIRO: usize = 17;

crate::params! {
    MODEL = "model", "Modelo", "Model", "main", 0, 17, 0, "", Lin, [
        ("Bombo", "Kick"), ("808", "808"), ("Tarola", "Snare"), ("Palmada", "Clap"), ("Aro", "Rim"),
        ("Contratiempo cerrado", "Closed hat"), ("Contratiempo abierto", "Open hat"), ("Platillo de ritmo", "Ride"), ("Platillo de choque", "Crash"),
        ("Tom", "Tom"), ("Shaker", "Shaker"), ("Cencerro", "Cowbell"), ("Conga", "Conga"), ("Tic", "Tick"), ("Metal", "Metal"),
        ("Impacto", "Impact"), ("Subida", "Riser"), ("Güiro", "Güiro")];
    TUNE = "tune", "Afinación", "Tune", "main", -24, 24, 0, "st", Lin;
    DECAY = "decay", "Caída", "Decay", "main", 0, 1, 0.5, "", Lin;
    TONE = "tone", "Tono", "Tone", "main", 0, 1, 0.5, "", Lin;
    PUNCH = "punch", "Golpe", "Punch", "main", 0, 1, 0.5, "", Lin;
    BEND = "bend", "Barrido", "Sweep", "shape", 0, 1, 0.5, "", Lin;
    NOISE = "noise", "Ruido", "Noise", "shape", 0, 1, 0.5, "", Lin;
    DRIVE = "drive", "Empuje", "Drive", "shape", 0, 1, 0.3, "", Lin;
    GLIDE = "glide", "Deslizar", "Glide", "shape", 0, 0.5, 0.06, "s", Lin;
    WIDTH = "width", "Anchura", "Width", "shape", 0, 1, 0.5, "", Lin;
    VELOCITY = "velocity", "Fuerza", "Velocity", "out", 0, 1, 0.8, "", Lin;
    LEVEL = "level", "Salida", "Output", "out", -24, 12, 0, "dB", Lin;
}

pub fn unit() -> Unit {
    Unit {
        kind: "drum",
        name: text("Percusión", "Drum"),
        what: text(
            "Una voz de batería hecha con un modelo: bombo, 808, tarola, palmada, platillos, toms, metales, güiro, impactos y subidas. Las notas la afinan.",
            "One drum voice made from a model: kick, 808, snare, clap, cymbals, toms, metal, güiro, impacts and risers. The notes tune it.",
        ),
        group: "instrument",
        mix: None,
        params: params(),
    }
}
