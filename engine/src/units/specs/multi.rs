//! The parameters of `multi`: an instrument made of recordings (a pack). The recordings carry the sound; the knobs
//! are what a player still does with it: how a note starts and ends, the vibrato, how bright it is.
use crate::units::spec::{text, Unit};

crate::params! {
    ATTACK = "attack", "Ataque", "Attack", "amp", 0.001, 4, 0.004, "s", Log;
    RELEASE = "release", "Soltar", "Release", "amp", 0.005, 8, 0.25, "s", Log;
    BRIGHT = "bright", "Brillo", "Brightness", "tone", 0, 1, 1, "", Lin;
    VEL_BRIGHT = "velBright", "Brillo por fuerza", "Brightness by velocity", "tone", 0, 1, 0.3, "", Lin;
    BLEND = "blend", "Mezcla entre grabaciones", "Blend between recordings", "tone", 0, 1, 0.5, "", Lin;
    VIBRATO = "vibrato", "Vibrato", "Vibrato", "vibrato", 0, 100, 0, "ct", Lin;
    VIB_RATE = "vibRate", "Velocidad del vibrato", "Vibrato rate", "vibrato", 0.5, 12, 5.5, "Hz", Log;
    VIB_DELAY = "vibDelay", "Retardo del vibrato", "Vibrato delay", "vibrato", 0, 2, 0.25, "s", Lin;
    LEGATO = "legato", "Ligado", "Legato", "play", 0, 1, 0, "", Lin, [("No", "Off"), ("Sí", "On")];
    GLIDE = "glide", "Paso entre notas", "Note change", "play", 0.005, 0.5, 0.06, "s", Log;
    ROBIN = "robin", "Tomas en turno", "Takes in turn", "play", 0, 1, 1, "", Lin, [("No", "Off"), ("Sí", "On")];
    PITCH = "pitch", "Tono", "Pitch", "play", -24, 24, 0, "st", Lin;
    FINE = "fine", "Afinación fina", "Fine tune", "play", -100, 100, 0, "ct", Lin;
    VELOCITY = "velocity", "Fuerza", "Velocity", "out", 0, 1, 0.7, "", Lin;
    LEVEL = "level", "Salida", "Output", "out", -24, 12, 0, "dB", Lin;
}

pub fn unit() -> Unit {
    Unit {
        kind: "multi",
        name: text("Instrumento grabado", "Recorded instrument"),
        what: text(
            "Toca un instrumento real hecho de grabaciones (un paquete): cada tecla y cada fuerza tienen la suya. Con ataque, soltar, vibrato, brillo y ligado.",
            "Plays a real instrument made of recordings (a pack): every key and every strength has its own. With attack, release, vibrato, brightness and legato.",
        ),
        group: "instrument",
        mix: None,
        params: params(),
    }
}
