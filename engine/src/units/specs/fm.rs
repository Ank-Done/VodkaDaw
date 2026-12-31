//! The parameters of `fm`: four sine operators that bend each other's phase. Operator 1 is always heard.
use crate::units::spec::{text, Unit};

crate::params! {
    ALGO = "algo", "Conexión", "Algorithm", "main", 0, 7, 0, "", Lin, [
        ("4→3→2→1", "4→3→2→1"), ("(4+3)→2→1", "(4+3)→2→1"), ("4→2→1 y 3→1", "4→2→1 and 3→1"), ("(4+3+2)→1", "(4+3+2)→1"),
        ("4→3 y 2→1, dos sonidos", "4→3 and 2→1, two sounds"), ("4→(3, 2, 1)", "4→(3, 2, 1)"), ("4→3, y 2 y 1 solos", "4→3, 2 and 1 alone"), ("Los cuatro solos", "All four alone")];
    FEEDBACK = "feedback", "Realimentación", "Feedback", "main", 0, 1, 0, "", Lin;
    KEY_SCALE = "keyScale", "Menos brillo arriba", "Darker up high", "main", 0, 1, 0.5, "", Lin;
    VIB_RATE = "vibRate", "Velocidad del vibrato", "Vibrato rate", "main", 0.1, 12, 5, "Hz", Log;
    VIB_DEPTH = "vibDepth", "Vibrato", "Vibrato", "main", 0, 100, 0, "ct", Lin;
    GLIDE = "glide", "Deslizar", "Glide", "main", 0, 2, 0.06, "s", Lin;
    VELOCITY = "velocity", "Fuerza", "Velocity", "main", 0, 1, 0.7, "", Lin;
    LEVEL = "level", "Salida", "Output", "main", -24, 12, 0, "dB", Lin;
    RATIO1 = "ratio1", "Razón 1", "Ratio 1", "op1", 0.25, 20, 1, "", Lin;
    FINE1 = "fine1", "Fino 1", "Fine 1", "op1", -50, 50, 0, "ct", Lin;
    LEVEL1 = "level1", "Nivel 1", "Level 1", "op1", 0, 1, 1, "", Lin;
    ATTACK1 = "attack1", "Ataque 1", "Attack 1", "op1", 0.001, 4, 0.003, "s", Log;
    DECAY1 = "decay1", "Caída 1", "Decay 1", "op1", 0.005, 12, 1.5, "s", Log;
    SUSTAIN1 = "sustain1", "Sostén 1", "Sustain 1", "op1", 0, 1, 0.6, "", Lin;
    RELEASE1 = "release1", "Soltar 1", "Release 1", "op1", 0.005, 8, 0.3, "s", Log;
    VEL1 = "vel1", "Con la fuerza 1", "By velocity 1", "op1", 0, 1, 0.3, "", Lin;
    RATIO2 = "ratio2", "Razón 2", "Ratio 2", "op2", 0.25, 20, 1, "", Lin;
    FINE2 = "fine2", "Fino 2", "Fine 2", "op2", -50, 50, 0, "ct", Lin;
    LEVEL2 = "level2", "Nivel 2", "Level 2", "op2", 0, 1, 0.4, "", Lin;
    ATTACK2 = "attack2", "Ataque 2", "Attack 2", "op2", 0.001, 4, 0.003, "s", Log;
    DECAY2 = "decay2", "Caída 2", "Decay 2", "op2", 0.005, 12, 0.8, "s", Log;
    SUSTAIN2 = "sustain2", "Sostén 2", "Sustain 2", "op2", 0, 1, 0.2, "", Lin;
    RELEASE2 = "release2", "Soltar 2", "Release 2", "op2", 0.005, 8, 0.3, "s", Log;
    VEL2 = "vel2", "Con la fuerza 2", "By velocity 2", "op2", 0, 1, 0.7, "", Lin;
    RATIO3 = "ratio3", "Razón 3", "Ratio 3", "op3", 0.25, 20, 2, "", Lin;
    FINE3 = "fine3", "Fino 3", "Fine 3", "op3", -50, 50, 0, "ct", Lin;
    LEVEL3 = "level3", "Nivel 3", "Level 3", "op3", 0, 1, 0, "", Lin;
    ATTACK3 = "attack3", "Ataque 3", "Attack 3", "op3", 0.001, 4, 0.003, "s", Log;
    DECAY3 = "decay3", "Caída 3", "Decay 3", "op3", 0.005, 12, 0.8, "s", Log;
    SUSTAIN3 = "sustain3", "Sostén 3", "Sustain 3", "op3", 0, 1, 0.2, "", Lin;
    RELEASE3 = "release3", "Soltar 3", "Release 3", "op3", 0.005, 8, 0.3, "s", Log;
    VEL3 = "vel3", "Con la fuerza 3", "By velocity 3", "op3", 0, 1, 0.7, "", Lin;
    RATIO4 = "ratio4", "Razón 4", "Ratio 4", "op4", 0.25, 20, 3, "", Lin;
    FINE4 = "fine4", "Fino 4", "Fine 4", "op4", -50, 50, 0, "ct", Lin;
    LEVEL4 = "level4", "Nivel 4", "Level 4", "op4", 0, 1, 0, "", Lin;
    ATTACK4 = "attack4", "Ataque 4", "Attack 4", "op4", 0.001, 4, 0.003, "s", Log;
    DECAY4 = "decay4", "Caída 4", "Decay 4", "op4", 0.005, 12, 0.3, "s", Log;
    SUSTAIN4 = "sustain4", "Sostén 4", "Sustain 4", "op4", 0, 1, 0, "", Lin;
    RELEASE4 = "release4", "Soltar 4", "Release 4", "op4", 0.005, 8, 0.3, "s", Log;
    VEL4 = "vel4", "Con la fuerza 4", "By velocity 4", "op4", 0, 1, 0.7, "", Lin;
}
/// How many parameters one operator has: operator `k` (0 to 3) starts at `RATIO1 + k * PER_OP`.
pub const PER_OP: usize = RATIO2 - RATIO1;

pub fn unit() -> Unit {
    Unit {
        kind: "fm",
        name: text("FM", "FM"),
        what: text(
            "Cuatro osciladores de seno que se doblan la fase entre sí: pianos eléctricos, campanas, bajos de goma y metales de cristal.",
            "Four sine oscillators that bend each other's phase: electric pianos, bells, rubber basses and glassy brass.",
        ),
        group: "instrument",
        mix: None,
        params: params(),
    }
}
