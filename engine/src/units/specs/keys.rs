//! The parameters of the four smaller instruments: `pluck`, `organ`, `choir` and `sampler`.
use crate::units::spec::{text, Unit};

pub mod pluck {
    crate::params! {
        MODEL = "model", "Modelo", "Model", "main", 0, 4, 0, "", Lin, [("Cuerda", "String"), ("Madera", "Wood bar"), ("Metal", "Metal bar"), ("Cristal", "Glass"), ("Campana", "Bell")];
        DECAY = "decay", "Caída", "Decay", "main", 0.05, 12, 2.5, "s", Log;
        BRIGHT = "bright", "Brillo", "Brightness", "main", 0, 1, 0.6, "", Lin;
        DAMP = "damp", "Apagado", "Damping", "main", 0, 1, 0.35, "", Lin;
        POS = "pos", "Punto de ataque", "Strike point", "main", 0.02, 0.5, 0.18, "", Lin;
        STIFF = "stiff", "Rigidez", "Stiffness", "tone", 0, 1, 0.1, "", Lin;
        DETUNE = "detune", "Cuerda doble", "Double string", "tone", 0, 1, 0.15, "", Lin;
        BODY = "body", "Cuerpo", "Body", "tone", 0, 1, 0.35, "", Lin;
        TREMOLO = "tremolo", "Trémolo", "Tremolo", "tone", 0, 1, 0, "", Lin;
        RELEASE = "release", "Soltar", "Release", "out", 0.01, 4, 0.25, "s", Log;
        WIDTH = "width", "Anchura", "Width", "out", 0, 1, 0.4, "", Lin;
        VELOCITY = "velocity", "Fuerza", "Velocity", "out", 0, 1, 0.8, "", Lin;
        LEVEL = "level", "Salida", "Output", "out", -24, 12, 0, "dB", Lin;
    }
}
pub mod organ {
    crate::params! {
        BAR16 = "bar16", "16'", "16'", "bars", 0, 1, 0.8, "", Lin;
        BAR513 = "bar513", "5 1/3'", "5 1/3'", "bars", 0, 1, 0.4, "", Lin;
        BAR8 = "bar8", "8'", "8'", "bars", 0, 1, 1, "", Lin;
        BAR4 = "bar4", "4'", "4'", "bars", 0, 1, 0.5, "", Lin;
        BAR223 = "bar223", "2 2/3'", "2 2/3'", "bars", 0, 1, 0.2, "", Lin;
        BAR2 = "bar2", "2'", "2'", "bars", 0, 1, 0.3, "", Lin;
        BAR135 = "bar135", "1 3/5'", "1 3/5'", "bars", 0, 1, 0, "", Lin;
        BAR113 = "bar113", "1 1/3'", "1 1/3'", "bars", 0, 1, 0, "", Lin;
        BAR1 = "bar1", "1'", "1'", "bars", 0, 1, 0.1, "", Lin;
        PERC = "perc", "Percusión", "Percussion", "perc", 0, 1, 0.3, "", Lin;
        PERC_HARM = "percHarm", "Armónico", "Harmonic", "perc", 0, 1, 0, "", Lin, [("Segundo", "Second"), ("Tercero", "Third")];
        PERC_DECAY = "percDecay", "Caída", "Decay", "perc", 0.05, 1, 0.25, "s", Log;
        CLICK = "click", "Clic de tecla", "Key click", "perc", 0, 1, 0.3, "", Lin;
        ROTARY = "rotary", "Altavoz giratorio", "Rotary speaker", "speaker", 0, 2, 1, "", Lin, [("Parado", "Off"), ("Lento", "Slow"), ("Rápido", "Fast")];
        ROTARY_DEPTH = "rotaryDepth", "Profundidad", "Depth", "speaker", 0, 1, 0.5, "", Lin;
        DRIVE = "drive", "Empuje", "Drive", "speaker", 0, 1, 0.15, "", Lin;
        ATTACK = "attack", "Ataque", "Attack", "out", 0.001, 1, 0.004, "s", Log;
        RELEASE = "release", "Soltar", "Release", "out", 0.005, 4, 0.03, "s", Log;
        VELOCITY = "velocity", "Fuerza", "Velocity", "out", 0, 1, 0.2, "", Lin;
        LEVEL = "level", "Salida", "Output", "out", -24, 12, 0, "dB", Lin;
    }
}
pub mod choir {
    crate::params! {
        VOWEL = "vowel", "Vocal", "Vowel", "main", 0, 4, 0, "", Lin;
        VOICES_N = "voices", "Cantantes", "Singers", "main", 1, 6, 3, "n", Lin;
        DETUNE = "detune", "Desafinación", "Detune", "main", 0, 1, 0.35, "", Lin;
        GENDER = "gender", "Tamaño de la voz", "Voice size", "main", -6, 6, 0, "st", Lin;
        BREATH = "breath", "Aire", "Breath", "main", 0, 1, 0.2, "", Lin;
        BRIGHT = "bright", "Brillo", "Brightness", "main", 0, 1, 0.5, "", Lin;
        VIB_RATE = "vibRate", "Velocidad del vibrato", "Vibrato rate", "vibrato", 2, 9, 5.2, "Hz", Lin;
        VIB_DEPTH = "vibDepth", "Vibrato", "Vibrato", "vibrato", 0, 60, 18, "ct", Lin;
        ATTACK = "attack", "Ataque", "Attack", "out", 0.005, 4, 0.12, "s", Log;
        RELEASE = "release", "Soltar", "Release", "out", 0.01, 8, 0.5, "s", Log;
        WIDTH = "width", "Anchura", "Width", "out", 0, 1, 0.8, "", Lin;
        VELOCITY = "velocity", "Fuerza", "Velocity", "out", 0, 1, 0.5, "", Lin;
        LEVEL = "level", "Salida", "Output", "out", -24, 12, 0, "dB", Lin;
    }
}
pub mod sampler {
    crate::params! {
        MODE = "mode", "Modo", "Mode", "main", 0, 2, 0, "", Lin, [("Notas", "Keys"), ("Un golpe", "One shot"), ("Trozos en las teclas", "Slices on the keys")];
        PITCH = "pitch", "Tono", "Pitch", "main", -24, 24, 0, "st", Lin;
        FINE = "fine", "Fino", "Fine", "main", -100, 100, 0, "ct", Lin;
        START = "start", "Inicio", "Start", "range", 0, 1, 0, "", Lin;
        END = "end", "Fin", "End", "range", 0, 1, 1, "", Lin;
        REVERSE = "reverse", "Al revés", "Reverse", "range", 0, 1, 0, "", Lin, [("No", "No"), ("Sí", "Yes")];
        SLICES = "slices", "Trozos", "Slices", "range", 1, 64, 8, "n", Lin;
        LOOP = "loop", "Bucle", "Loop", "loop", 0, 2, 0, "", Lin, [("No", "Off"), ("Adelante", "Forward"), ("Ida y vuelta", "Back and forth")];
        LOOP_START = "loopStart", "Inicio del bucle", "Loop start", "loop", 0, 1, 0, "", Lin;
        LOOP_END = "loopEnd", "Fin del bucle", "Loop end", "loop", 0, 1, 1, "", Lin;
        LOOP_FADE = "loopFade", "Fundido del bucle", "Loop crossfade", "loop", 0, 0.5, 0.05, "", Lin;
        ATTACK = "attack", "Ataque", "Attack", "amp", 0.001, 4, 0.001, "s", Log;
        DECAY = "decay", "Caída", "Decay", "amp", 0.005, 8, 0.3, "s", Log;
        SUSTAIN = "sustain", "Sostén", "Sustain", "amp", 0, 1, 1, "", Lin;
        RELEASE = "release", "Soltar", "Release", "amp", 0.005, 8, 0.05, "s", Log;
        FILTER_TYPE = "filterType", "Tipo de filtro", "Filter type", "filter", 0, 3, 0, "", Lin, [("Sin filtro", "No filter"), ("Paso bajo", "Low pass"), ("Paso banda", "Band pass"), ("Paso alto", "High pass")];
        CUTOFF = "cutoff", "Corte", "Cutoff", "filter", 20, 20000, 8000, "Hz", Log;
        RESO = "reso", "Resonancia", "Resonance", "filter", 0, 1, 0.15, "", Lin;
        VELOCITY = "velocity", "Fuerza", "Velocity", "out", 0, 1, 0.8, "", Lin;
        LEVEL = "level", "Salida", "Output", "out", -24, 12, 0, "dB", Lin;
    }
}

fn instrument(kind: &'static str, name: (&str, &str), what: (&str, &str), params: Vec<crate::units::spec::Param>) -> Unit {
    Unit { kind, name: text(name.0, name.1), what: text(what.0, what.1), group: "instrument", mix: None, params }
}

pub fn units() -> Vec<Unit> {
    vec![
        instrument("pluck", ("Cuerdas y barras", "Strings and bars"),
            ("Cuerdas pulsadas y barras golpeadas hechas con un modelo físico: guitarras, arpas, marimbas, cajas de música, cristal y campanas.",
             "Plucked strings and struck bars made by a physical model: guitars, harps, marimbas, music boxes, glass and bells."), pluck::params()),
        instrument("organ", ("Órgano", "Organ"),
            ("Nueve tiradores, percusión, clic de tecla y altavoz giratorio.", "Nine drawbars, percussion, key click and a rotary speaker."), organ::params()),
        instrument("choir", ("Coro", "Choir"),
            ("Varios cantantes con vocales que se pueden mover de la a la u.", "Several singers with vowels that can move from ah to oo."), choir::params()),
        instrument("sampler", ("Sampler", "Sampler"),
            ("Toca un sonido de un archivo: afinado en las teclas, de un golpe, o cortado en trozos. Con bucle, al revés, envolvente y filtro.",
             "Plays a sound from a file: tuned across the keys, as a one shot, or cut into slices. With loop, reverse, envelope and filter."), sampler::params()),
    ]
}
