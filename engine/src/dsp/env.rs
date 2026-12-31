//! The envelope of a note: attack, decay to a sustain level, release. It never jumps: a new attack starts from where
//! the level stands, and a release falls smoothly to nothing, so a note can be cut or struck again without a click.

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Idle,
    Attack,
    Decay,
    Release,
}

#[derive(Clone, Copy, Debug)]
pub struct Adsr {
    pub level: f32,
    stage: Stage,
    up: f32,
    down: f32,
    sustain: f32,
    off: f32,
}

/// The shortest attack and release: under half a millisecond the ear hears a click instead of a start.
pub const SHORTEST: f32 = 0.0005;

impl Default for Adsr {
    fn default() -> Self {
        Adsr { level: 0.0, stage: Stage::Idle, up: 1.0, down: 0.999, sustain: 1.0, off: 0.999 }
    }
}

impl Adsr {
    /// Times in seconds. Decay and release name the time in which 95 % of the way is done (three time constants),
    /// which is what a hand on the knob expects.
    pub fn set(&mut self, attack: f32, decay: f32, sustain: f32, release: f32, rate: f32) {
        self.up = 1.0 / (attack.max(SHORTEST) * rate);
        self.down = (-3.0 / (decay.max(SHORTEST) * rate)).exp();
        self.sustain = sustain.clamp(0.0, 1.0);
        self.off = (-3.0 / (release.max(SHORTEST * 2.0) * rate)).exp();
    }
    pub fn gate_on(&mut self) {
        self.stage = Stage::Attack;
    }
    pub fn gate_off(&mut self) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Release;
        }
    }
    /// Starts from silence, for a voice that is used anew.
    pub fn restart(&mut self) {
        self.level = 0.0;
        self.stage = Stage::Attack;
    }
    #[inline(always)]
    pub fn next(&mut self) -> f32 {
        match self.stage {
            Stage::Idle => {}
            Stage::Attack => {
                self.level += self.up;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => self.level = self.sustain + (self.level - self.sustain) * self.down,
            Stage::Release => {
                self.level *= self.off;
                // -90 dB: below what 16 bit can hold. Stopping here frees the voice.
                if self.level < 3e-5 {
                    self.level = 0.0;
                    self.stage = Stage::Idle;
                }
            }
        }
        self.level
    }
    pub fn done(&self) -> bool {
        self.stage == Stage::Idle
    }
    pub fn released(&self) -> bool {
        matches!(self.stage, Stage::Release | Stage::Idle)
    }
    /// A decay that has come to rest at a sustain of zero has ended too: a plucked sound needs no note-off to stop.
    pub fn faded(&self) -> bool {
        self.stage == Stage::Idle || (self.stage == Stage::Decay && self.sustain <= 0.0 && self.level < 3e-5)
    }
}
