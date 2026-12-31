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
// Models are only ever added at the end: a project names its drum by this number.
pub const KICK_ACOUSTIC: usize = 18;
pub const KICK_HARD: usize = 19;
pub const SNARE_ACOUSTIC: usize = 20;
pub const SNARE_TIGHT: usize = 21;
pub const BRUSH: usize = 22;
pub const SNAP: usize = 23;
pub const SIDESTICK: usize = 24;
pub const TOM_ACOUSTIC: usize = 25;
pub const BONGO: usize = 26;
pub const DJEMBE: usize = 27;
pub const TIMBALE: usize = 28;
pub const CLAVE: usize = 29;
pub const WOODBLOCK: usize = 30;
pub const TRIANGLE: usize = 31;
pub const AGOGO: usize = 32;
pub const CAJON: usize = 33;
pub const CABASA: usize = 34;
pub const MARACA: usize = 35;
pub const VIBRASLAP: usize = 36;
pub const ZAP: usize = 37;
pub const LOGDRUM: usize = 38;
pub const TAIKO: usize = 39;
pub const TIMPANI: usize = 40;
pub const PEDAL_HAT: usize = 41;
pub const SPLASH: usize = 42;
pub const CHINA: usize = 43;
pub const TAMBOURINE: usize = 44;
pub const HAT_NOISE: usize = 45;
pub const HAT_FM: usize = 46;
/// The last model.
pub const LAST: usize = 46;

crate::params! {
    MODEL = "model", "Modelo", "Model", "main", 0, 46, 0, "", Lin, [
        ("Bombo", "Kick"), ("808", "808"), ("Tarola", "Snare"), ("Palmada", "Clap"), ("Aro", "Rim"),
        ("Contratiempo cerrado", "Closed hat"), ("Contratiempo abierto", "Open hat"), ("Platillo de ritmo", "Ride"), ("Platillo de choque", "Crash"),
        ("Tom", "Tom"), ("Shaker", "Shaker"), ("Cencerro", "Cowbell"), ("Conga", "Conga"), ("Tic", "Tick"), ("Metal", "Metal"),
        ("Impacto", "Impact"), ("Subida", "Riser"), ("Güiro", "Güiro"),
        ("Bombo acústico", "Acoustic kick"), ("Bombo duro", "Hard kick"), ("Tarola acústica", "Acoustic snare"), ("Tarola seca", "Tight snare"), ("Escobilla", "Brush"), ("Chasquido", "Finger snap"), ("Baqueta cruzada", "Side stick"), ("Tom acústico", "Acoustic tom"), ("Bongó", "Bongo"), ("Yembé", "Djembe"), ("Timbal", "Timbale"), ("Clave", "Clave"), ("Caja china", "Wood block"), ("Triángulo", "Triangle"), ("Agogó", "Agogo"), ("Cajón", "Cajon"), ("Cabasa", "Cabasa"), ("Maraca", "Maraca"), ("Quijada", "Rattle"), ("Zap", "Zap"), ("Tambor de tronco", "Log drum"), ("Taiko", "Taiko"), ("Timbal de orquesta", "Timpani"), ("Contratiempo de pedal", "Pedal hat"), ("Platillo splash", "Splash"), ("Platillo china", "China"), ("Pandero", "Tambourine"), ("Contratiempo de ruido", "Noise hat"), ("Contratiempo de cristal", "Glass hat")];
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
            "Una voz de batería hecha con un modelo: bombos, 808, tarolas, palmadas, platillos, toms, percusión de mano, maderas, metales, impactos y subidas. Las notas la afinan.",
            "One drum voice made from a model: kicks, 808, snares, claps, cymbals, toms, hand percussion, wood, metal, impacts and risers. The notes tune it.",
        ),
        group: "instrument",
        mix: None,
        params: listed(),
    }
}

/// The models as the first version had them end: automation lines of old songs count their shares up to here.
pub const FIRST_LAST: usize = GUIRO;

/// The parameters as the catalog shows them: the model list keeps its old end for automation and is sorted into
/// short lists, since nobody reads forty-seven names in one.
fn listed() -> Vec<crate::units::spec::Param> {
    use crate::units::spec::ChoiceSet;
    let mut all = params();
    let set = |es: &str, en: &str, items: &[usize]| ChoiceSet { name: text(es, en), items: items.iter().map(|i| *i as u32).collect() };
    all[MODEL].auto_max = Some(FIRST_LAST as f32);
    all[MODEL].sets = vec![
        set("Bombos", "Kicks", &[KICK, K808, KICK_ACOUSTIC, KICK_HARD]),
        set("Tarolas", "Snares", &[SNARE, SNARE_ACOUSTIC, SNARE_TIGHT, BRUSH]),
        set("Palmadas y aros", "Claps and rims", &[CLAP, SNAP, RIM, SIDESTICK]),
        set("Contratiempos", "Hats", &[CLOSED_HAT, OPEN_HAT, PEDAL_HAT, HAT_NOISE, HAT_FM]),
        set("Platillos", "Cymbals", &[RIDE, CRASH, SPLASH, CHINA]),
        set("Toms y tambores grandes", "Toms and big drums", &[TOM, TOM_ACOUSTIC, TAIKO, TIMPANI]),
        set("Percusión de mano", "Hand percussion", &[CONGA, BONGO, DJEMBE, TIMBALE, CAJON]),
        set("Maderas y metales", "Wood and metal", &[COWBELL, TICK, METAL, CLAVE, WOODBLOCK, TRIANGLE, AGOGO, LOGDRUM]),
        set("Sonajas", "Shakers", &[SHAKER, GUIRO, CABASA, MARACA, VIBRASLAP, TAMBOURINE]),
        set("Efectos", "Effects", &[IMPACT, RISER, ZAP]),
    ];
    all
}
