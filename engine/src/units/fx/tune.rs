//! `tune`: brings a voice onto the notes of a key while it sings.
//!
//! It listens for the pitch (`dsp::pitch::Tracker`), finds the nearest note of the key, and lays the voice down
//! again that much higher or lower (`dsp::psola::Shifter`), which keeps the colour of the voice. How quickly the
//! correction follows the voice is the whole character of the effect: at once, and every slide and vibrato is
//! ironed flat onto the note (the robot); slowly, and only the note as a whole is moved while the singer's own
//! movement stays.
use crate::dsp::pitch::{hz_midi, nearest, Tracker};
use crate::dsp::psola::Shifter;
use crate::dsp::{semis, Ctx};
use crate::units::specs::fx::tune::*;
use crate::units::Effect;

/// The scales of the list, as the steps from their first note.
const SCALES: [&[u8]; 11] = [
    &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    &[0, 2, 4, 5, 7, 9, 11],
    &[0, 2, 3, 5, 7, 8, 10],
    &[0, 2, 3, 5, 7, 8, 11],
    &[0, 2, 3, 5, 7, 9, 10],
    &[0, 1, 3, 5, 7, 8, 10],
    &[0, 2, 4, 6, 7, 9, 11],
    &[0, 2, 4, 5, 7, 9, 10],
    &[0, 2, 4, 7, 9],
    &[0, 3, 5, 7, 10],
    &[0, 3, 5, 6, 7, 10],
];
/// Measurements that are kept until the sound they are about is laid down.
const KEPT: usize = 16;

pub struct Tune {
    p: [f32; SIZE + 1],
    rate: f32,
    tracker: Tracker,
    shifter: Shifter,
    /// Samples taken so far.
    now: u64,
    /// The last measurements: the sample each is about, and the pitch there in Hz (0: nothing sung).
    heard: [(u64, f32); KEPT],
    newest: usize,
    /// The measurement that is in use, and how many came after it.
    behind: usize,
    /// How long a measurement waits before it is used, in samples.
    lag: u64,
    period: f32,
    /// The note the voice is held to, as a MIDI number, or NaN while nothing is sung.
    note: f32,
    /// Where the voice is with its vibrato evened out: the note is chosen by this, so a wide vibrato between two
    /// notes is held on one of them and not thrown from one to the other.
    calm: f32,
    /// Seconds since the note began.
    age: f32,
    /// The correction in semitones, as it follows the voice.
    moved: f32,
    ratio: f32,
}

impl Tune {
    pub fn new(rate: f32) -> Tune {
        let mut t = Tune {
            p: [0.0; SIZE + 1], rate, tracker: Tracker::new(rate), shifter: Shifter::new(rate), now: 0, heard: [(0, 0.0); KEPT], newest: 0, behind: 0,
            // A measurement is used as soon as it is there, 16 ms before the sound it is about is laid down.
            // Held back for those 16 ms (rate / 70 less than the shifter's delay) a robot irons a vibrato
            // flatter (3.5 cents of swing left, not 9.4), but a held note came out duller: its mouth read 1.1
            // semitones lower, against 0.3 this way (tests/voice.rs). The colour of the voice was chosen.
            lag: 0,
            period: 0.0, note: f32::NAN, calm: 0.0, age: 0.0, moved: 0.0, ratio: 1.0,
        };
        for (i, param) in params().iter().enumerate() {
            t.p[i] = param.default;
        }
        t
    }
    /// The notes the voice may land on, as twelve bits.
    fn notes(&self, song: u16) -> u16 {
        let key = self.p[KEY].round() as usize;
        if key == 0 {
            return song;
        }
        let scale = SCALES[(self.p[SCALE].round() as usize).min(SCALES.len() - 1)];
        scale.iter().fold(0, |bits, step| bits | 1 << ((key - 1 + *step as usize) % 12))
    }
    /// A new measurement comes into use: where the voice is, and so how far it has to be moved.
    fn follow(&mut self, hz: f32, song: u16, seconds: f32) {
        if hz <= 0.0 {
            (self.period, self.note) = (0.0, f32::NAN);
            return;
        }
        let tone = hz_midi(hz);
        // A leap of more than a semitone and a half is a new note, not a vibrato.
        let started = self.note.is_nan() || (tone - self.calm).abs() > 1.5;
        self.age = if started { 0.0 } else { self.age + seconds };
        self.calm = if started { tone } else { self.calm + (tone - self.calm) * (1.0 - (-seconds / 0.06).exp()) };
        let near = nearest(self.notes(song), self.calm);
        // The note that is held stays until another one is clearly nearer: a voice half-way between two notes
        // must not flutter from one to the other.
        if started || (self.calm - self.note).abs() > (self.calm - near).abs() + 0.2 {
            self.note = near;
        }
        let wanted = (self.note - tone) * self.p[AMOUNT];
        // From 0.4 s (only the note as a whole is moved) to nothing (every moment is held on the note).
        let slow = 0.4 * (1.0 - self.p[SPEED]).powi(2);
        // A new note finds its place in its first tenth of a second, whatever the speed: the first measurements of
        // a note are its least sure ones. From there on the correction follows at its speed.
        let slow = if self.age < 0.1 { slow.min(0.03) } else { slow };
        let share = if started || slow < 1e-4 { 1.0 } else { 1.0 - (-seconds / slow).exp() };
        self.moved += (wanted - self.moved) * share;
        self.period = self.rate / hz;
        self.ratio = semis(self.moved + self.p[TRANSPOSE]);
    }
}

impl Effect for Tune {
    fn set(&mut self, param: usize, value: f32) {
        if let Some(p) = self.p.get_mut(param) {
            *p = value;
        }
    }
    fn process(&mut self, ctx: &Ctx, left: &mut [f32], right: &mut [f32], _: Option<(&[f32], &[f32])>) {
        let size = semis(self.p[SIZE]);
        for i in 0..left.len() {
            if let Some(h) = self.tracker.push(0.5 * (left[i] + right[i])) {
                self.newest = (self.newest + 1) % KEPT;
                self.heard[self.newest] = (self.now.saturating_sub(h.ago as u64), h.hz);
                self.behind = (self.behind + 1).min(KEPT - 1);
            }
            // The next measurement comes into use when the sound that is laid down has reached its place.
            while self.behind > 0 {
                let next = (self.newest + KEPT - (self.behind - 1)) % KEPT;
                let (at, hz) = self.heard[next];
                if at + self.lag > self.now {
                    break;
                }
                let before = self.heard[(next + KEPT - 1) % KEPT].0;
                self.behind -= 1;
                self.follow(hz, ctx.key, at.saturating_sub(before).clamp(1, 4096) as f32 / self.rate);
            }
            (left[i], right[i]) = self.shifter.run(left[i], right[i], self.period, self.ratio, size);
            self.now += 1;
        }
    }
    fn reset(&mut self) {
        self.tracker.reset();
        self.shifter.reset();
        (self.now, self.newest, self.behind, self.period, self.note, self.moved, self.ratio) = (0, 0, 0, 0.0, f32::NAN, 0.0, 1.0);
        self.heard = [(0, 0.0); KEPT];
    }
}
