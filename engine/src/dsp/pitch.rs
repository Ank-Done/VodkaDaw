//! Finding the pitch of a voice: how many times a second its wave repeats.
//!
//! The wave of a sung note repeats after one period. We look for the shortest shift at which the wave lies on top
//! of itself again (McLeod's "normalised square difference": 1 when the two copies are equal, 0 when they have
//! nothing in common). That is done twice. First coarsely, on a copy of the sound with a quarter of its samples,
//! over every shift a voice can have: this says which shift it is, and keeps octaves apart. Then finely, on the
//! sound itself, over three periods around the place asked for and only near that shift: this says the period to
//! a small part of a sample, and follows a vibrato without lagging behind it.
//!
//! `track` does this for a whole recording, `Tracker` for a sound that arrives sample by sample.

/// The lowest and the highest tone that is looked for, in Hz: below a bass, above a soprano.
pub const LOW: f32 = 70.0;
pub const HIGH: f32 = 1100.0;
/// The coarse copy has about this many samples a second.
const COARSE: f32 = 11_025.0;
/// Samples of the coarse copy that are compared at a time: 46 ms, three periods of the lowest tone.
const WINDOW: usize = 512;
/// How alike the wave and its shifted copy must be to count as sung. Hiss and breath stay far below.
const SUNG: f32 = 0.5;
/// Quieter than this (-60 dB) is silence, whatever shape it has.
const QUIET: f32 = 0.001;

pub fn hz_midi(hz: f32) -> f32 {
    69.0 + 12.0 * (hz / 440.0).log2()
}

/// The twelve notes as bits (bit 0 is C): those of a scale that starts on `root`.
pub fn key_notes(root: u8, scale: crate::model::Scale) -> u16 {
    use crate::model::Scale::*;
    let steps: &[u8] = match scale {
        Major => &[0, 2, 4, 5, 7, 9, 11],
        Minor => &[0, 2, 3, 5, 7, 8, 10],
        HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
        Dorian => &[0, 2, 3, 5, 7, 9, 10],
        Phrygian => &[0, 1, 3, 5, 7, 8, 10],
        Lydian => &[0, 2, 4, 6, 7, 9, 11],
        Mixolydian => &[0, 2, 4, 5, 7, 9, 10],
        PentatonicMajor => &[0, 2, 4, 7, 9],
        PentatonicMinor => &[0, 3, 5, 7, 10],
        Blues => &[0, 3, 5, 6, 7, 10],
    };
    steps.iter().fold(0, |bits, step| bits | 1 << ((root % 12 + step) % 12))
}

/// The note of `notes` (twelve bits, bit 0 is C) nearest to a tone given as a MIDI number with a fraction.
pub fn nearest(notes: u16, midi: f32) -> f32 {
    let notes = if notes & 0xFFF == 0 { 0xFFF } else { notes };
    let near = midi.round() as i32;
    let mut best = near as f32;
    let mut gap = f32::MAX;
    for n in near - 6..=near + 6 {
        if notes >> n.rem_euclid(12) & 1 == 1 && (n as f32 - midi).abs() < gap {
            (best, gap) = (n as f32, (n as f32 - midi).abs());
        }
    }
    best
}

/// How many samples of the sound make one of the coarse copy.
fn factor(rate: f32) -> usize {
    ((rate / COARSE).round() as usize).max(1)
}

/// The weights that take everything out of the sound that the coarse copy cannot hold.
fn low_pass(factor: usize) -> Vec<f32> {
    let taps = factor * 8 + 1;
    let mid = (taps / 2) as f32;
    let cut = 0.45 / factor as f32;
    let mut w: Vec<f32> = (0..taps)
        .map(|i| {
            let x = i as f32 - mid;
            let sinc = if x == 0.0 { 2.0 * cut } else { (std::f32::consts::TAU * cut * x).sin() / (std::f32::consts::PI * x) };
            sinc * (0.5 + 0.5 * (std::f32::consts::PI * x / (mid + 1.0)).cos())
        })
        .collect();
    let sum: f32 = w.iter().sum();
    w.iter_mut().for_each(|v| *v /= sum);
    w
}

/// A place where the wave repeats: the shift in samples, and how alike the two copies are there (0 to 1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Repeat {
    lag: f32,
    alike: f32,
}

/// The top of a curve through three points next to each other: how far from the middle one it lies, and how high.
fn top(a: f32, b: f32, c: f32) -> (f32, f32) {
    let bend = a - 2.0 * b + c;
    if bend >= -1e-12 {
        return (0.0, b);
    }
    let d = (0.5 * (a - c) / bend).clamp(-0.5, 0.5);
    (d, b - 0.25 * (a - c) * d)
}

/// The shifts between `lo` and `hi` at which `w` repeats: the one to believe first, then up to two others, best
/// first. `nsdf` is room to work in, `hi + 2` long.
fn repeats(w: &[f32], lo: usize, hi: usize, nsdf: &mut [f32]) -> [Repeat; 3] {
    let n = w.len();
    let hi = hi.min(n / 2).min(nsdf.len().saturating_sub(2));
    let mut found = [Repeat::default(); 3];
    if hi <= lo + 1 {
        return found;
    }
    let mut both: f32 = 2.0 * w.iter().map(|x| x * x).sum::<f32>();
    nsdf[0] = 1.0;
    for lag in 1..=hi + 1 {
        both -= w[lag - 1] * w[lag - 1] + w[n - lag] * w[n - lag];
        let same: f32 = w[..n - lag].iter().zip(&w[lag..]).map(|(a, b)| a * b).sum();
        nsdf[lag] = if both > 1e-12 { 2.0 * same / both } else { 0.0 };
    }
    // The highest point of every stretch above zero, after the first one (a wave is always like itself unshifted).
    let mut tops = [Repeat::default(); 24];
    let mut count = 0;
    let mut lag = 1;
    while lag <= hi && nsdf[lag] > 0.0 {
        lag += 1;
    }
    while lag <= hi {
        if nsdf[lag] <= 0.0 {
            lag += 1;
            continue;
        }
        let mut best = lag;
        while lag <= hi && nsdf[lag] > 0.0 {
            if nsdf[lag] > nsdf[best] {
                best = lag;
            }
            lag += 1;
        }
        // A stretch that is still rising at the last shift has its top beyond what a voice can do.
        if best >= lo && best < hi && count < tops.len() {
            let (d, v) = top(nsdf[best - 1], nsdf[best], nsdf[best + 1]);
            tops[count] = Repeat { lag: best as f32 + d, alike: v.min(1.0) };
            count += 1;
        }
    }
    let tops = &mut tops[..count];
    let Some(highest) = tops.iter().map(|t| t.alike).reduce(f32::max) else { return found };
    // The first shift that is nearly as good as the best one: twice and three times a period repeat as well as
    // the period itself, and half a period only does when the wave has almost no odd overtones.
    let first = tops.iter().position(|t| t.alike >= 0.93 * highest).unwrap_or(0);
    found[0] = tops[first];
    tops[first].alike = -1.0;
    for slot in found.iter_mut().skip(1) {
        let Some(next) = (0..tops.len()).filter(|i| tops[*i].alike > 0.0).max_by(|a, b| tops[*a].alike.total_cmp(&tops[*b].alike)) else { break };
        *slot = tops[next];
        tops[next].alike = -1.0;
    }
    found
}

/// The period around `centre`, to a part of a sample, when it is known to be near `guess` samples (within
/// `spread` of it, as a share). `x` gives the sample at a place, silence where there is none. Answers with the
/// period and with how alike the wave is to itself one period on.
pub fn refine(x: &impl Fn(i64) -> f32, centre: i64, guess: f32, spread: f32) -> (f32, f32) {
    let half = ((guess * 1.5) as i64).clamp(24, 1024);
    let reach = (guess * spread).max(3.0);
    let lo = ((guess - reach).floor() as i64).max(2);
    let hi = ((guess + reach).ceil() as i64).max(lo + 2);
    let alike = |lag: i64| {
        // The two copies lie on both sides of the centre, so the answer is about that place and not about later.
        let from = centre - half - lag / 2;
        let (mut same, mut both) = (0f32, 0f32);
        for j in from..from + 2 * half {
            let (a, b) = (x(j), x(j + lag));
            same += a * b;
            both += a * a + b * b;
        }
        if both > 1e-12 { 2.0 * same / both } else { 0.0 }
    };
    let (mut best, mut best_v, mut before, mut prev_v) = (lo, f32::MIN, 0.0, alike(lo - 1));
    let mut after = 0.0;
    let mut cur = alike(lo);
    for lag in lo..=hi {
        let next = alike(lag + 1);
        if cur > best_v {
            (best, best_v, before, after) = (lag, cur, prev_v, next);
        }
        (prev_v, cur) = (cur, next);
    }
    let (d, v) = top(before, best_v, after);
    (best as f32 + d, v.clamp(0.0, 1.0))
}

/// The pitch of a recording, measured every hundredth of a second.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Track {
    pub rate: u32,
    /// How many frames the recording has.
    pub frames: usize,
    /// Frames of the sound between two measurements. Measurement `i` is about the frame `i * hop`.
    pub hop: usize,
    /// The pitch in Hz, or 0 where nothing is sung: silence, breath, a consonant.
    pub hz: Vec<f32>,
    /// How loud the sound is there (the root of the mean square).
    pub level: Vec<f32>,
}

impl Track {
    /// The pitch at a frame of the sound, between the two measurements around it. 0 where nothing is sung.
    pub fn at(&self, frame: f64) -> f32 {
        if self.hz.is_empty() || self.hop == 0 {
            return 0.0;
        }
        let x = (frame / self.hop as f64).max(0.0);
        let i = (x as usize).min(self.hz.len() - 1);
        let j = (i + 1).min(self.hz.len() - 1);
        let (a, b) = (self.hz[i], self.hz[j]);
        let t = (x - i as f64).clamp(0.0, 1.0) as f32;
        match (a > 0.0, b > 0.0) {
            // Along the ear's scale: halfway between two tones is their geometric mean.
            (true, true) => a * (b / a).powf(t),
            (true, false) if t < 0.5 => a,
            (false, true) if t >= 0.5 => b,
            _ => 0.0,
        }
    }
    /// The same in MIDI numbers (69 is the A of 440 Hz), `None` where nothing is sung.
    pub fn midi(&self) -> Vec<Option<f32>> {
        self.hz.iter().map(|hz| (*hz > 0.0).then(|| hz_midi(*hz))).collect()
    }
}

/// Measures the pitch of a whole recording. `mono` is one channel. Slow (about a hundredth of the recording's
/// own length): never in the sound thread.
pub fn track(mono: &[f32], rate: u32) -> Track {
    let ratef = rate.max(8000) as f32;
    let f = factor(ratef);
    let hop = (ratef / 100.0).round() as usize;
    let frames = mono.len() / hop + 1;
    let weights = low_pass(f);
    let mid = (weights.len() / 2) as i64;
    let at = |i: i64| if i >= 0 && (i as usize) < mono.len() { mono[i as usize] } else { 0.0 };
    let coarse: Vec<f32> = (0..mono.len() / f + 1).map(|k| weights.iter().enumerate().map(|(j, w)| w * at((k * f) as i64 + j as i64 - mid)).sum()).collect();
    let coarse_at = |i: i64| if i >= 0 && (i as usize) < coarse.len() { coarse[i as usize] } else { 0.0 };
    let coarse_rate = ratef / f as f32;
    let (lo, hi) = ((coarse_rate / HIGH).floor() as usize, (coarse_rate / LOW).ceil() as usize);

    let mut nsdf = vec![0f32; hi + 3];
    let mut window = vec![0f32; WINDOW];
    let mut found: Vec<[Repeat; 3]> = Vec::with_capacity(frames);
    let mut level = Vec::with_capacity(frames);
    for i in 0..frames {
        let centre = (i * hop) as i64;
        let from = centre - (hop / 2) as i64;
        level.push(((from..from + hop as i64).map(|j| at(j).powi(2)).sum::<f32>() / hop as f32).sqrt());
        let start = centre / f as i64 - (WINDOW / 2) as i64;
        window.iter_mut().enumerate().for_each(|(j, v)| *v = coarse_at(start + j as i64));
        let loud = (window.iter().map(|v| v * v).sum::<f32>() / WINDOW as f32).sqrt();
        found.push(if loud < QUIET { [Repeat::default(); 3] } else { repeats(&window, lo, hi, &mut nsdf) });
    }
    // A single measurement an octave away from all its neighbours is a slip: if it saw their tone too, it takes it.
    let tone = |r: Repeat| if r.alike >= SUNG && r.lag > 0.0 { (coarse_rate / r.lag).log2() } else { f32::NAN };
    let first: Vec<f32> = found.iter().map(|c| tone(c[0])).collect();
    let mut near = Vec::with_capacity(15);
    for i in 0..frames {
        if first[i].is_nan() {
            continue;
        }
        near.clear();
        near.extend(first[i.saturating_sub(7)..(i + 8).min(frames)].iter().filter(|v| !v.is_nan()));
        near.sort_by(f32::total_cmp);
        let around = near[near.len() / 2];
        if (first[i] - around).abs() > 0.4 {
            if let Some(k) = (1..3).find(|k| (tone(found[i][*k]) - around).abs() < 0.1 && found[i][*k].alike >= 0.8 * found[i][0].alike) {
                found[i].swap(0, k);
            }
        }
    }
    let mut hz: Vec<f32> = (0..frames)
        .map(|i| {
            let r = found[i][0];
            if r.alike < SUNG || r.lag <= 0.0 {
                return 0.0;
            }
            let (period, alike) = refine(&at, (i * hop) as i64, r.lag * f as f32, 0.04);
            if alike >= SUNG * 0.8 && period > 0.0 { ratef / period } else { 0.0 }
        })
        .collect();
    mend(&mut hz);
    Track { rate, frames: mono.len(), hop, hz, level }
}

/// Takes out sung stretches too short to be a note, and fills the short holes inside a note.
fn mend(hz: &mut [f32]) {
    let n = hz.len();
    let mut i = 0;
    while i < n {
        if hz[i] > 0.0 {
            i += 1;
            continue;
        }
        let from = i;
        while i < n && hz[i] <= 0.0 {
            i += 1;
        }
        // A hole of up to three measurements between two tones less than two semitones apart is one note.
        if from > 0 && i < n && i - from <= 3 && (hz[i] / hz[from - 1]).log2().abs() < 2.0 / 12.0 {
            let (a, b) = (hz[from - 1], hz[i]);
            for j in from..i {
                hz[j] = a * (b / a).powf((j + 1 - from) as f32 / (i + 1 - from) as f32);
            }
        }
    }
    let mut i = 0;
    while i < n {
        if hz[i] <= 0.0 {
            i += 1;
            continue;
        }
        let from = i;
        while i < n && hz[i] > 0.0 {
            i += 1;
        }
        if i - from < 3 {
            hz[from..i].fill(0.0);
        }
    }
}

/// One sung note, as it was found in a recording.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Found {
    /// The first frame of the sound that belongs to it, with the consonant that leads into it, and the frame
    /// after its last.
    pub s: usize,
    pub e: usize,
    /// The tone it is held at, as a MIDI number with a fraction (60.25 is a quarter of a semitone above middle C).
    pub midi: f32,
}

/// Cuts a recording into its notes: a new one starts where the voice goes silent, or where its tone, with the
/// vibrato taken out, has moved away and stays away.
pub fn notes(track: &Track) -> Vec<Found> {
    let n = track.hz.len();
    let midi: Vec<f32> = track.hz.iter().map(|hz| if *hz > 0.0 { hz_midi(*hz) } else { f32::NAN }).collect();
    // The middle value of a fifth of a second: one turn of a vibrato, so only the tone it circles is left.
    let mut calm = vec![f32::NAN; n];
    let mut near = Vec::with_capacity(21);
    for i in 0..n {
        if midi[i].is_nan() {
            continue;
        }
        near.clear();
        let (mut a, mut b) = (i, i);
        while a > 0 && i - a < 10 && !midi[a - 1].is_nan() {
            a -= 1;
        }
        while b + 1 < n && b - i < 10 && !midi[b + 1].is_nan() {
            b += 1;
        }
        near.extend_from_slice(&midi[a..=b]);
        near.sort_by(f32::total_cmp);
        calm[i] = near[near.len() / 2];
    }
    // In measurements: (first, one past the last).
    let mut cuts: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < n {
        if calm[i].is_nan() {
            i += 1;
            continue;
        }
        let mut from = i;
        let (mut sum, mut count, mut away) = (0f32, 0usize, 0usize);
        while i < n && !calm[i].is_nan() {
            let centre = if count >= 3 { sum / count as f32 } else { calm[i] };
            away = if (calm[i] - centre).abs() > 0.6 { away + 1 } else { 0 };
            // Six measurements in a row more than 0.6 semitones off: the voice has gone to another note.
            if away >= 6 {
                let cut = i + 1 - away;
                cuts.push((from, cut));
                (from, sum, count, away) = (cut, 0.0, 0, 0);
                i = cut;
                continue;
            }
            sum += calm[i];
            count += 1;
            i += 1;
        }
        cuts.push((from, i));
    }
    // A piece under 50 ms is the slide into its neighbour, not a note.
    let mut k = 0;
    while k < cuts.len() {
        if cuts[k].1 - cuts[k].0 >= 5 {
            k += 1;
        } else if k + 1 < cuts.len() && cuts[k + 1].0 == cuts[k].1 {
            cuts[k + 1].0 = cuts[k].0;
            cuts.remove(k);
        } else if k > 0 && cuts[k - 1].1 == cuts[k].0 {
            cuts[k - 1].1 = cuts[k].1;
            cuts.remove(k);
        } else {
            cuts.remove(k);
        }
    }
    let frame = |measure: usize| (measure * track.hop).saturating_sub(track.hop / 2).min(track.frames);
    let mut out: Vec<Found> = Vec::with_capacity(cuts.len());
    for (a, b) in cuts {
        // The tone it is held at: the mean of its middle, with the vibrato taken out first. A plain mean or middle
        // value leans to whichever side the last, unfinished turn of a vibrato is on.
        let tones: Vec<f32> = calm[a + (b - a) / 10..b - (b - a) / 10].iter().copied().filter(|v| !v.is_nan()).collect();
        if tones.is_empty() {
            continue;
        }
        let loud = track.level[a..b].iter().fold(0f32, |m, v| m.max(*v));
        // The consonant before the note belongs to it: back over what is not sung but can be heard, 120 ms at most.
        let floor = (loud * 0.05).max(QUIET * 3.0);
        let mut lead = a;
        while lead > 0 && a - lead < 12 && midi[lead - 1].is_nan() && track.level[lead - 1] > floor {
            lead -= 1;
        }
        let s = frame(lead).max(out.last().map_or(0, |last| last.e));
        let e = frame(b);
        if e > s {
            out.push(Found { s, e, midi: tones.iter().sum::<f32>() / tones.len() as f32 });
        }
    }
    out
}

/// What a `Tracker` heard.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heard {
    /// The pitch in Hz, 0 when nothing is sung.
    pub hz: f32,
    /// How many samples ago the place lies that this is about.
    pub ago: f32,
}

/// The pitch of a sound that arrives sample by sample. Made once; `push` asks for no memory.
pub struct Tracker {
    rate: f32,
    factor: usize,
    weights: Vec<f32>,
    /// The newest samples, each written twice, so that the newest `len` always lie in a row.
    full: Vec<f32>,
    full_at: usize,
    coarse: Vec<f32>,
    coarse_at: usize,
    phase: usize,
    hop: usize,
    since: usize,
    nsdf: Vec<f32>,
    /// The tone of the last measurement, as a power of two, or NaN: a singer does not leap an octave in 5 ms.
    last: f32,
    /// How many measurements in a row said another octave than `last`.
    other: u8,
    lo: usize,
    hi: usize,
}

impl Tracker {
    pub fn new(rate: f32) -> Tracker {
        let rate = rate.max(8000.0);
        let factor = factor(rate);
        let coarse_rate = rate / factor as f32;
        let (lo, hi) = ((coarse_rate / HIGH).floor() as usize, (coarse_rate / LOW).ceil() as usize);
        let len = ((rate * 0.09) as usize).next_power_of_two();
        Tracker {
            rate, factor, weights: low_pass(factor), full: vec![0.0; len * 2], full_at: 0, coarse: vec![0.0; WINDOW * 2], coarse_at: 0, phase: 0,
            hop: (rate * 0.0053) as usize, since: 0, nsdf: vec![0.0; hi + 3], last: f32::NAN, other: 0, lo, hi,
        }
    }
    pub fn reset(&mut self) {
        self.full.fill(0.0);
        self.coarse.fill(0.0);
        (self.since, self.phase, self.other, self.last) = (0, 0, 0, f32::NAN);
    }
    /// Takes one sample. About 190 times a second it answers with a new measurement.
    pub fn push(&mut self, x: f32) -> Option<Heard> {
        let len = self.full.len() / 2;
        self.full[self.full_at] = x;
        self.full[self.full_at + len] = x;
        self.full_at = (self.full_at + 1) % len;
        self.phase += 1;
        if self.phase == self.factor {
            self.phase = 0;
            let newest = &self.full[self.full_at + len - self.weights.len()..self.full_at + len];
            let v: f32 = newest.iter().zip(&self.weights).map(|(a, b)| a * b).sum();
            self.coarse[self.coarse_at] = v;
            self.coarse[self.coarse_at + WINDOW] = v;
            self.coarse_at = (self.coarse_at + 1) % WINDOW;
        }
        self.since += 1;
        if self.since < self.hop {
            return None;
        }
        self.since = 0;
        Some(self.measure())
    }
    fn measure(&mut self) -> Heard {
        let window = &self.coarse[self.coarse_at..self.coarse_at + WINDOW];
        let nothing = Heard { hz: 0.0, ago: (WINDOW * self.factor / 2) as f32 };
        let loud = (window.iter().map(|v| v * v).sum::<f32>() / WINDOW as f32).sqrt();
        if loud < QUIET {
            self.last = f32::NAN;
            return nothing;
        }
        let found = repeats(window, self.lo, self.hi, &mut self.nsdf);
        if found[0].alike < SUNG || found[0].lag <= 0.0 {
            self.last = f32::NAN;
            return nothing;
        }
        let coarse_rate = self.rate / self.factor as f32;
        let tone = |r: Repeat| if r.lag > 0.0 { (coarse_rate / r.lag).log2() } else { f32::NAN };
        let mut pick = found[0];
        // Away from the tone of a moment ago by more than five semitones: believed only when it stays, or when
        // nothing near the old tone repeats as well.
        if !self.last.is_nan() && (tone(pick) - self.last).abs() > 0.4 {
            let kept = (1..3).find(|k| (tone(found[*k]) - self.last).abs() < 0.12 && found[*k].alike >= 0.8 * pick.alike);
            match kept {
                Some(k) if self.other < 4 => {
                    pick = found[k];
                    self.other += 1;
                }
                _ => self.other = 0,
            }
        } else {
            self.other = 0;
        }
        self.last = tone(pick);
        let guess = pick.lag * self.factor as f32;
        // Three periods, as near to now as they fit.
        let back = (guess * 1.5) as i64 + (guess * 0.55) as i64 + 8;
        let len = self.full.len() / 2;
        let newest = &self.full[self.full_at..self.full_at + len];
        let at = |i: i64| {
            let j = len as i64 - 1 + i;
            if j >= 0 && j < len as i64 { newest[j as usize] } else { 0.0 }
        };
        let (period, alike) = refine(&at, -back, guess, 0.05);
        if alike < SUNG * 0.8 || period <= 0.0 {
            return nothing;
        }
        Heard { hz: self.rate / period, ago: back as f32 }
    }
}
