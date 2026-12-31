//! The parameters of `synth`: two oscillators of up to seven voices, sub, noise, filter with envelope, two LFOs.
use crate::units::spec::{text, Unit};

crate::params! {
    WAVE1 = "wave1", "Onda 1", "Wave 1", "osc1", 0, 3, 0, "", Lin, [("Sierra", "Saw"), ("Cuadrada", "Square"), ("Triángulo", "Triangle"), ("Seno", "Sine")];
    VOICES1 = "voices1", "Voces 1", "Voices 1", "osc1", 1, 7, 1, "n", Lin;
    DETUNE1 = "detune1", "Desafinación 1", "Detune 1", "osc1", 0, 1, 0.25, "", Lin;
    SPREAD1 = "spread1", "Apertura 1", "Spread 1", "osc1", 0, 1, 0.7, "", Lin;
    PULSE1 = "pulse1", "Ancho de pulso 1", "Pulse width 1", "osc1", 0.05, 0.95, 0.5, "", Lin;
    PITCH1 = "pitch1", "Tono 1", "Pitch 1", "osc1", -24, 24, 0, "st", Lin;
    FINE1 = "fine1", "Fino 1", "Fine 1", "osc1", -100, 100, 0, "ct", Lin;
    MIX1 = "mix1", "Nivel 1", "Level 1", "osc1", 0, 1, 0.8, "", Lin;
    WAVE2 = "wave2", "Onda 2", "Wave 2", "osc2", 0, 3, 1, "", Lin, [("Sierra", "Saw"), ("Cuadrada", "Square"), ("Triángulo", "Triangle"), ("Seno", "Sine")];
    VOICES2 = "voices2", "Voces 2", "Voices 2", "osc2", 1, 7, 1, "n", Lin;
    DETUNE2 = "detune2", "Desafinación 2", "Detune 2", "osc2", 0, 1, 0.25, "", Lin;
    SPREAD2 = "spread2", "Apertura 2", "Spread 2", "osc2", 0, 1, 0.7, "", Lin;
    PULSE2 = "pulse2", "Ancho de pulso 2", "Pulse width 2", "osc2", 0.05, 0.95, 0.5, "", Lin;
    PITCH2 = "pitch2", "Tono 2", "Pitch 2", "osc2", -24, 24, 0, "st", Lin;
    FINE2 = "fine2", "Fino 2", "Fine 2", "osc2", -100, 100, 0, "ct", Lin;
    MIX2 = "mix2", "Nivel 2", "Level 2", "osc2", 0, 1, 0, "", Lin;
    SUB = "sub", "Sub", "Sub", "mix", 0, 1, 0, "", Lin;
    SUB_OCT = "subOct", "Octava del sub", "Sub octave", "mix", 0, 2, 1, "", Lin, [("La misma", "Same"), ("Una abajo", "One down"), ("Dos abajo", "Two down")];
    NOISE = "noise", "Ruido", "Noise", "mix", 0, 1, 0, "", Lin;
    FILTER_TYPE = "filterType", "Tipo de filtro", "Filter type", "filter", 0, 4, 0, "", Lin, [("Paso bajo 12", "Low pass 12"), ("Paso bajo 24", "Low pass 24"), ("Paso banda", "Band pass"), ("Paso alto", "High pass"), ("Sin filtro", "No filter")];
    CUTOFF = "cutoff", "Corte", "Cutoff", "filter", 20, 20000, 8000, "Hz", Log;
    RESO = "reso", "Resonancia", "Resonance", "filter", 0, 1, 0.15, "", Lin;
    KEY_TRACK = "keyTrack", "Sigue la nota", "Key tracking", "filter", 0, 1, 0.3, "", Lin;
    FILTER_DRIVE = "filterDrive", "Empuje", "Drive", "filter", 0, 1, 0, "", Lin;
    FILTER_ENV = "filterEnv", "Envolvente", "Envelope", "filterEnv", -8, 8, 0, "oct", Lin;
    F_ATTACK = "filterAttack", "Ataque", "Attack", "filterEnv", 0.001, 4, 0.002, "s", Log;
    F_DECAY = "filterDecay", "Caída", "Decay", "filterEnv", 0.005, 8, 0.3, "s", Log;
    F_SUSTAIN = "filterSustain", "Sostén", "Sustain", "filterEnv", 0, 1, 0, "", Lin;
    F_RELEASE = "filterRelease", "Soltar", "Release", "filterEnv", 0.005, 8, 0.3, "s", Log;
    F_VELOCITY = "filterVelocity", "Con la fuerza", "By velocity", "filterEnv", 0, 1, 0.5, "", Lin;
    ATTACK = "attack", "Ataque", "Attack", "amp", 0.001, 4, 0.004, "s", Log;
    DECAY = "decay", "Caída", "Decay", "amp", 0.005, 8, 0.4, "s", Log;
    SUSTAIN = "sustain", "Sostén", "Sustain", "amp", 0, 1, 0.7, "", Lin;
    RELEASE = "release", "Soltar", "Release", "amp", 0.005, 8, 0.2, "s", Log;
    VELOCITY = "velocity", "Fuerza", "Velocity", "amp", 0, 1, 0.75, "", Lin;
    LEVEL = "level", "Salida", "Output", "amp", -24, 12, 0, "dB", Lin;
    LFO1_WAVE = "lfo1Wave", "Forma LFO 1", "LFO 1 shape", "lfo1", 0, 4, 0, "", Lin, [("Seno", "Sine"), ("Triángulo", "Triangle"), ("Sierra", "Saw"), ("Cuadrada", "Square"), ("Azar", "Random")];
    LFO1_RATE = "lfo1Rate", "Velocidad LFO 1", "LFO 1 rate", "lfo1", 0.05, 30, 5, "Hz", Log;
    LFO1_DELAY = "lfo1Delay", "Entrada LFO 1", "LFO 1 fade in", "lfo1", 0, 2, 0, "s", Lin;
    LFO1_PITCH = "lfo1Pitch", "Vibrato", "Vibrato", "lfo1", 0, 100, 0, "ct", Lin;
    LFO1_CUTOFF = "lfo1Cutoff", "Al corte", "To cutoff", "lfo1", -4, 4, 0, "oct", Lin;
    LFO1_AMP = "lfo1Amp", "Trémolo", "Tremolo", "lfo1", 0, 1, 0, "", Lin;
    LFO2_WAVE = "lfo2Wave", "Forma LFO 2", "LFO 2 shape", "lfo2", 0, 4, 1, "", Lin, [("Seno", "Sine"), ("Triángulo", "Triangle"), ("Sierra", "Saw"), ("Cuadrada", "Square"), ("Azar", "Random")];
    LFO2_RATE = "lfo2Rate", "Velocidad LFO 2", "LFO 2 rate", "lfo2", 0.05, 30, 0.5, "Hz", Log;
    LFO2_CUTOFF = "lfo2Cutoff", "Al corte", "To cutoff", "lfo2", -4, 4, 0, "oct", Lin;
    LFO2_PULSE = "lfo2Pulse", "Al ancho de pulso", "To pulse width", "lfo2", 0, 0.45, 0, "", Lin;
    LFO2_PAN = "lfo2Pan", "Al paneo", "To pan", "lfo2", 0, 1, 0, "", Lin;
    MODE = "mode", "Voces", "Voices", "voice", 0, 2, 0, "", Lin, [("Varias", "Poly"), ("Una", "Mono"), ("Una, ligada", "Mono, legato")];
    GLIDE = "glide", "Deslizar", "Glide", "voice", 0, 2, 0.06, "s", Lin;
    BEND = "bend", "Caída de tono", "Pitch drop", "voice", -24, 24, 0, "st", Lin;
    BEND_TIME = "bendTime", "Tiempo de la caída", "Drop time", "voice", 0.005, 2, 0.05, "s", Log;
}

pub fn unit() -> Unit {
    Unit {
        kind: "synth",
        name: text("Sintetizador", "Synth"),
        what: text(
            "Dos osciladores de hasta siete voces cada uno, sub, ruido, filtro con envolvente y dos LFO. Bajos, colchones, solistas, metales y acordes salen de aquí.",
            "Two oscillators of up to seven voices each, sub, noise, a filter with its envelope and two LFOs. Basses, pads, leads, brass and stabs come from here.",
        ),
        group: "instrument",
        mix: None,
        params: params(),
    }
}
