//! The parameters of the thirteen effects. Each slot of the mixer has besides these its own "mix" and on/off.
use crate::units::spec::{text, Unit};

pub mod eq {
    // Band 1 is a low shelf, band 5 a high shelf, the three between are bells. The screens draw the curve from
    // the same formulas (`dsp::biquad::Coefs`).
    crate::params! {
        FREQ1 = "freq1", "Frecuencia 1", "Frequency 1", "band1", 20, 20000, 90, "Hz", Log;
        GAIN1 = "gain1", "Ganancia 1", "Gain 1", "band1", -18, 18, 0, "dB", Lin;
        Q1 = "q1", "Q 1", "Q 1", "band1", 0.3, 12, 0.71, "", Log;
        FREQ2 = "freq2", "Frecuencia 2", "Frequency 2", "band2", 20, 20000, 300, "Hz", Log;
        GAIN2 = "gain2", "Ganancia 2", "Gain 2", "band2", -18, 18, 0, "dB", Lin;
        Q2 = "q2", "Q 2", "Q 2", "band2", 0.3, 12, 1, "", Log;
        FREQ3 = "freq3", "Frecuencia 3", "Frequency 3", "band3", 20, 20000, 1000, "Hz", Log;
        GAIN3 = "gain3", "Ganancia 3", "Gain 3", "band3", -18, 18, 0, "dB", Lin;
        Q3 = "q3", "Q 3", "Q 3", "band3", 0.3, 12, 1, "", Log;
        FREQ4 = "freq4", "Frecuencia 4", "Frequency 4", "band4", 20, 20000, 3500, "Hz", Log;
        GAIN4 = "gain4", "Ganancia 4", "Gain 4", "band4", -18, 18, 0, "dB", Lin;
        Q4 = "q4", "Q 4", "Q 4", "band4", 0.3, 12, 1, "", Log;
        FREQ5 = "freq5", "Frecuencia 5", "Frequency 5", "band5", 20, 20000, 9000, "Hz", Log;
        GAIN5 = "gain5", "Ganancia 5", "Gain 5", "band5", -18, 18, 0, "dB", Lin;
        Q5 = "q5", "Q 5", "Q 5", "band5", 0.3, 12, 0.71, "", Log;
        LOW_CUT = "lowCut", "Corte de graves", "Low cut", "cuts", 10, 1000, 10, "Hz", Log;
        HIGH_CUT = "highCut", "Corte de agudos", "High cut", "cuts", 1000, 22000, 22000, "Hz", Log;
    }
}
pub mod filter {
    crate::params! {
        TYPE = "type", "Tipo", "Type", "main", 0, 4, 0, "", Lin, [("Paso bajo 12", "Low pass 12"), ("Paso bajo 24", "Low pass 24"), ("Paso banda", "Band pass"), ("Paso alto", "High pass"), ("Muesca", "Notch")];
        CUTOFF = "cutoff", "Corte", "Cutoff", "main", 20, 20000, 1200, "Hz", Log;
        RESO = "reso", "Resonancia", "Resonance", "main", 0, 1, 0.2, "", Lin;
        DRIVE = "drive", "Empuje", "Drive", "main", 0, 1, 0, "", Lin;
        LFO_RATE = "lfoRate", "Velocidad", "Rate", "move", 0, 9, 4, "", Lin, [("4 compases", "4 bars"), ("2 compases", "2 bars"), ("1 compás", "1 bar"), ("1/2", "1/2"), ("1/4", "1/4"), ("1/8", "1/8"), ("1/16", "1/16"), ("1/4 tresillo", "1/4 triplet"), ("1/8 tresillo", "1/8 triplet"), ("1/8 con puntillo", "1/8 dotted")];
        LFO_DEPTH = "lfoDepth", "Vaivén", "Sweep", "move", 0, 4, 0, "oct", Lin;
        FOLLOW = "follow", "Sigue el volumen", "Follows the level", "move", -4, 4, 0, "oct", Lin;
    }
}
pub mod comp {
    crate::params! {
        THRESHOLD = "threshold", "Umbral", "Threshold", "main", -60, 0, -18, "dB", Lin;
        RATIO = "ratio", "Razón", "Ratio", "main", 1, 20, 4, ":1", Log;
        ATTACK = "attack", "Ataque", "Attack", "main", 0.0001, 0.2, 0.01, "s", Log;
        RELEASE = "release", "Soltar", "Release", "main", 0.01, 2, 0.15, "s", Log;
        KNEE = "knee", "Codo", "Knee", "main", 0, 24, 6, "dB", Lin;
        MAKEUP = "makeup", "Compensación", "Make-up", "main", 0, 24, 0, "dB", Lin;
    }
}
pub mod duck {
    // Without a strip to listen to it pumps in time with the song; with one it gives way whenever that strip sounds.
    crate::params! {
        DEPTH = "depth", "Profundidad", "Depth", "main", 0, 1, 0.7, "", Lin;
        RATE = "rate", "Cada", "Every", "main", 0, 3, 1, "", Lin, [("1/8", "1/8"), ("1/4", "1/4"), ("1/2", "1/2"), ("Compás", "Bar")];
        HOLD = "hold", "Espera", "Hold", "main", 0, 0.5, 0.02, "s", Lin;
        RELEASE = "release", "Regreso", "Return", "main", 0.02, 1, 0.22, "s", Log;
        THRESHOLD = "threshold", "Umbral al escuchar", "Threshold when listening", "main", -60, 0, -30, "dB", Lin;
    }
}
pub mod reverb {
    crate::params! {
        SIZE = "size", "Tamaño", "Size", "main", 0, 1, 0.55, "", Lin;
        DECAY = "decay", "Duración", "Decay", "main", 0.1, 20, 2.2, "s", Log;
        DAMP = "damp", "Apagado", "Damping", "main", 0, 1, 0.45, "", Lin;
        PREDELAY = "predelay", "Retardo previo", "Pre-delay", "main", 0, 0.25, 0.015, "s", Lin;
        LOW_CUT = "lowCut", "Corte de graves", "Low cut", "tone", 20, 1000, 150, "Hz", Log;
        MOD = "mod", "Movimiento", "Movement", "tone", 0, 1, 0.3, "", Lin;
        WIDTH = "width", "Anchura", "Width", "tone", 0, 1, 1, "", Lin;
    }
}
pub mod delay {
    crate::params! {
        TIME = "time", "Tiempo", "Time", "main", 0, 11, 6, "", Lin, [("1/32", "1/32"), ("1/16 tresillo", "1/16 triplet"), ("1/16", "1/16"), ("1/8 tresillo", "1/8 triplet"), ("1/16 con puntillo", "1/16 dotted"), ("1/8", "1/8"), ("1/8 con puntillo", "1/8 dotted"), ("1/4 tresillo", "1/4 triplet"), ("1/4", "1/4"), ("1/4 con puntillo", "1/4 dotted"), ("1/2", "1/2"), ("Compás", "Bar")];
        FEEDBACK = "feedback", "Repeticiones", "Feedback", "main", 0, 0.95, 0.4, "", Lin;
        MODE = "mode", "Modo", "Mode", "main", 0, 1, 1, "", Lin, [("Recto", "Straight"), ("De lado a lado", "Ping-pong")];
        TONE = "tone", "Tono", "Tone", "tone", 0, 1, 0.6, "", Lin;
        LOW_CUT = "lowCut", "Corte de graves", "Low cut", "tone", 20, 1000, 250, "Hz", Log;
        MOD = "mod", "Vaivén", "Wobble", "tone", 0, 1, 0, "", Lin;
    }
}
pub mod chorus {
    crate::params! {
        RATE = "rate", "Velocidad", "Rate", "main", 0.05, 8, 0.4, "Hz", Log;
        DEPTH = "depth", "Profundidad", "Depth", "main", 0, 1, 0.5, "", Lin;
        DELAY = "delay", "Retardo", "Delay", "main", 0.001, 0.03, 0.011, "s", Log;
        FEEDBACK = "feedback", "Realimentación", "Feedback", "main", 0, 0.9, 0, "", Lin;
        WIDTH = "width", "Anchura", "Width", "main", 0, 1, 1, "", Lin;
    }
}
pub mod phaser {
    crate::params! {
        RATE = "rate", "Velocidad", "Rate", "main", 0.02, 8, 0.4, "Hz", Log;
        DEPTH = "depth", "Profundidad", "Depth", "main", 0, 1, 0.7, "", Lin;
        CENTER = "center", "Centro", "Centre", "main", 100, 6000, 900, "Hz", Log;
        FEEDBACK = "feedback", "Realimentación", "Feedback", "main", 0, 0.95, 0.4, "", Lin;
        STAGES = "stages", "Etapas", "Stages", "main", 0, 3, 1, "", Lin, [("4", "4"), ("6", "6"), ("8", "8"), ("12", "12")];
        SPREAD = "spread", "Anchura", "Width", "main", 0, 1, 0.5, "", Lin;
    }
}
pub mod drive {
    crate::params! {
        TYPE = "type", "Tipo", "Type", "main", 0, 3, 0, "", Lin, [("Suave", "Soft"), ("Duro", "Hard"), ("Pliegue", "Fold"), ("Triturar", "Crush")];
        AMOUNT = "amount", "Cantidad", "Amount", "main", 0, 1, 0.4, "", Lin;
        BIAS = "bias", "Asimetría", "Asymmetry", "main", 0, 1, 0, "", Lin;
        TONE = "tone", "Tono", "Tone", "main", 0, 1, 0.7, "", Lin;
        OUT = "out", "Salida", "Output", "main", -24, 12, 0, "dB", Lin;
    }
}
pub mod gate {
    crate::params! {
        RATE = "rate", "Paso", "Step", "main", 0, 3, 1, "", Lin, [("1/32", "1/32"), ("1/16", "1/16"), ("1/8", "1/8"), ("1/8 tresillo", "1/8 triplet")];
        DEPTH = "depth", "Profundidad", "Depth", "main", 0, 1, 1, "", Lin;
        SMOOTH = "smooth", "Suavidad", "Smoothness", "main", 0, 1, 0.2, "", Lin;
        STEP1 = "step1", "1", "1", "steps", 0, 1, 1, "", Lin;
        STEP2 = "step2", "2", "2", "steps", 0, 1, 0, "", Lin;
        STEP3 = "step3", "3", "3", "steps", 0, 1, 1, "", Lin;
        STEP4 = "step4", "4", "4", "steps", 0, 1, 1, "", Lin;
        STEP5 = "step5", "5", "5", "steps", 0, 1, 0, "", Lin;
        STEP6 = "step6", "6", "6", "steps", 0, 1, 1, "", Lin;
        STEP7 = "step7", "7", "7", "steps", 0, 1, 1, "", Lin;
        STEP8 = "step8", "8", "8", "steps", 0, 1, 0, "", Lin;
        STEP9 = "step9", "9", "9", "steps", 0, 1, 1, "", Lin;
        STEP10 = "step10", "10", "10", "steps", 0, 1, 0, "", Lin;
        STEP11 = "step11", "11", "11", "steps", 0, 1, 1, "", Lin;
        STEP12 = "step12", "12", "12", "steps", 0, 1, 1, "", Lin;
        STEP13 = "step13", "13", "13", "steps", 0, 1, 0, "", Lin;
        STEP14 = "step14", "14", "14", "steps", 0, 1, 1, "", Lin;
        STEP15 = "step15", "15", "15", "steps", 0, 1, 1, "", Lin;
        STEP16 = "step16", "16", "16", "steps", 0, 1, 0, "", Lin;
    }
}
pub mod width {
    crate::params! {
        WIDTH = "width", "Anchura", "Width", "main", 0, 2, 1.3, "", Lin;
        BASS_MONO = "bassMono", "Graves al centro hasta", "Bass to the centre below", "main", 20, 400, 120, "Hz", Log;
        HAAS = "haas", "Retardo de un lado", "Delay of one side", "main", 0, 0.03, 0, "s", Lin;
    }
}
pub mod limiter {
    crate::params! {
        CEILING = "ceiling", "Techo", "Ceiling", "main", -12, 0, -1, "dB", Lin;
        GAIN = "gain", "Ganancia", "Gain", "main", 0, 24, 0, "dB", Lin;
        RELEASE = "release", "Soltar", "Release", "main", 0.01, 1, 0.12, "s", Log;
    }
}
pub mod tune {
    // Key 0 follows the key of the song, and then the scale here is not asked. Speed: 0 lets every slide and
    // vibrato through and only moves the note as a whole, 1 holds every moment on the note like a machine.
    crate::params! {
        KEY = "key", "Tonalidad", "Key", "main", 0, 12, 0, "", Lin, [("La de la canción", "The song's own"), ("Do", "C"), ("Do♯", "C♯"), ("Re", "D"), ("Re♯", "D♯"), ("Mi", "E"), ("Fa", "F"), ("Fa♯", "F♯"), ("Sol", "G"), ("Sol♯", "G♯"), ("La", "A"), ("La♯", "A♯"), ("Si", "B")];
        SCALE = "scale", "Escala", "Scale", "main", 0, 10, 0, "", Lin, [("Todas las notas", "Every note"), ("Mayor", "Major"), ("Menor", "Minor"), ("Menor armónica", "Harmonic minor"), ("Dórica", "Dorian"), ("Frigia", "Phrygian"), ("Lidia", "Lydian"), ("Mixolidia", "Mixolydian"), ("Pentatónica mayor", "Major pentatonic"), ("Pentatónica menor", "Minor pentatonic"), ("Blues", "Blues")];
        SPEED = "speed", "De natural a robot", "Natural to robot", "main", 0, 1, 0.7, "", Lin;
        AMOUNT = "amount", "Cantidad", "Amount", "main", 0, 1, 1, "", Lin;
        TRANSPOSE = "transpose", "Transportar", "Transpose", "voice", -12, 12, 0, "st", Lin;
        SIZE = "size", "Tamaño de la voz", "Voice size", "voice", -12, 12, 0, "st", Lin;
    }
}

fn effect(kind: &'static str, mix: f32, name: (&str, &str), what: (&str, &str), params: Vec<crate::units::spec::Param>) -> Unit {
    Unit { kind, name: text(name.0, name.1), what: text(what.0, what.1), group: "effect", mix: Some(mix), params }
}

pub fn units() -> Vec<Unit> {
    vec![
        effect("eq", 1.0, ("Ecualizador", "Equaliser"), ("Cinco bandas: un estante grave, tres campanas y un estante agudo, más dos cortes.", "Five bands: a low shelf, three bells and a high shelf, plus two cuts."), eq::params()),
        effect("filter", 1.0, ("Filtro", "Filter"), ("Un filtro que se puede mover a mano, al compás o con el volumen del sonido.", "A filter that can be moved by hand, in time with the song or by the level of the sound."), filter::params()),
        effect("comp", 1.0, ("Compresor", "Compressor"), ("Baja lo que pasa del umbral. Puede escuchar a otra pista para dejarle sitio.", "Turns down what passes the threshold. It can listen to another strip to make room for it."), comp::params()),
        effect("duck", 1.0, ("Bombeo", "Ducker"), ("Agacha el sonido al compás o cada vez que suena la pista que escucha, como el bajo bajo el bombo.", "Ducks the sound in time, or whenever the strip it listens to plays, like a bass under a kick."), duck::params()),
        effect("reverb", 0.25, ("Reverberación", "Reverb"), ("Una sala, de un cuarto pequeño a una catedral.", "A room, from a small chamber to a cathedral."), reverb::params()),
        effect("delay", 0.3, ("Eco", "Delay"), ("Repeticiones al compás, rectas o de lado a lado.", "Repeats in time with the song, straight or from side to side."), delay::params()),
        effect("chorus", 0.5, ("Coro", "Chorus"), ("Dobla el sonido con copias que se mueven: más ancho y más lleno.", "Doubles the sound with copies that move: wider and fuller."), chorus::params()),
        effect("phaser", 0.5, ("Phaser", "Phaser"), ("Muescas que barren el sonido de arriba abajo.", "Notches that sweep up and down through the sound."), phaser::params()),
        effect("drive", 1.0, ("Saturación", "Drive"), ("Calor, distorsión, pliegue o trituración de bits, sin tonos falsos.", "Warmth, distortion, wave folding or bit crushing, without false tones."), drive::params()),
        effect("gate", 1.0, ("Puerta rítmica", "Rhythm gate"), ("Corta el sonido en dieciséis pasos al compás.", "Chops the sound in sixteen steps in time with the song."), gate::params()),
        effect("width", 1.0, ("Anchura", "Width"), ("Abre o cierra el estéreo y lleva los graves al centro.", "Opens or closes the stereo image and brings the bass to the centre."), width::params()),
        effect("limiter", 1.0, ("Limitador", "Limiter"), ("Sube el volumen sin pasar nunca del techo, también entre dos muestras.", "Makes it louder without ever passing the ceiling, also between two samples."), limiter::params()),
        effect("tune", 1.0, ("Afinador de voz", "Voice tuner"), ("Lleva una voz a las notas de la tonalidad, con suavidad o como un robot. Conserva el timbre, o lo hace más grande o más pequeño.", "Brings a voice onto the notes of the key, gently or like a robot. It keeps the colour of the voice, or makes it bigger or smaller."), tune::params()),
    ]
}
