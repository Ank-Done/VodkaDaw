//! Another pitch for a voice, without another mouth.
//!
//! A sung tone is a row of short bursts, one for each time the vocal folds close; the mouth rings after each of
//! them, and that ringing is what makes an "a" an "a". So the pitch is changed by moving the bursts and leaving
//! each one as it is: the sound is cut into grains of two periods, each around one burst and faded at both ends,
//! and the grains are laid down again closer together (higher) or further apart (lower). The ringing inside a
//! grain is untouched, so the vowel and the size of the voice stay. A grain played faster or slower on purpose
//! makes the mouth smaller or bigger. Where nothing is sung (breath, "s", "t") the grains are laid down exactly
//! where they came from, which gives back the sound as it was: a consonant is never smeared.
//!
//! `retune` does this to a recording, note by note; `Shifter` to a sound that arrives sample by sample.
use super::pitch::{hz_midi, Track, LOW};
use crate::model::TuneNote;
use crate::sound::Sound;

/// A curve through four samples next to each other, read between the two in the middle.
#[inline(always)]
fn between(a: f32, b: f32, c: f32, d: f32, t: f32) -> f32 {
    let c0 = b;
    let c1 = 0.5 * (c - a);
    let c2 = a - 2.5 * b + 2.0 * c - 0.5 * d;
    let c3 = 0.5 * (d - a) + 1.5 * (b - c);
    ((c3 * t + c2) * t + c1) * t + c0
}

/// The place between `from` and `to` around which the sound is loudest, measured over `reach` samples to each
/// side: where a burst of the voice lies.
fn loudest(x: &impl Fn(i64) -> f32, from: i64, to: i64, reach: i64) -> i64 {
    let mut sum: f32 = (from - reach..=from + reach).map(|i| x(i).powi(2)).sum();
    let (mut best, mut best_sum) = (from, sum);
    for n in from + 1..to {
        sum += x(n + reach).powi(2) - x(n - 1 - reach).powi(2);
        if sum > best_sum {
            (best, best_sum) = (n, sum);
        }
    }
    best
}

/// How far a burst is pulled from where the period says it should be towards where the sound is loudest. A
/// burst is found only to a whole sample, and a sample is a hundredth of a soprano's period: taken as found, the
/// grains would stand unevenly and the tone would tremble. Pulled a fifth of the way they stand as evenly as the
/// period is known, and still cannot drift off the bursts.
const PULL: f64 = 0.2;

/// A note that is still as it was sung: it is not worked on at all.
fn untouched(n: &TuneNote) -> bool {
    n.at == n.s && n.len == n.e.saturating_sub(n.s) && (n.pitch - n.was).abs() < 1e-4 && n.keep >= 0.9999 && n.gain_db.abs() < 1e-4
}

/// Whether these notes change anything about the recording they belong to.
pub fn changes(notes: &[TuneNote]) -> bool {
    notes.iter().any(|n| n.e > n.s && n.len > 0 && !untouched(n))
}

/// The bursts of the voice between two frames of a recording, one for each period where it sings.
fn marks(mono: &[f32], track: &Track, from: i64, to: i64) -> Vec<f64> {
    let rate = track.rate as f64;
    let x = |i: i64| if i >= 0 && (i as usize) < mono.len() { mono[i as usize] } else { 0.0 };
    let end = to.min(mono.len() as i64) as f64;
    let step = (track.hop as f64 / 2.0).max(1.0);
    let mut out = Vec::new();
    let mut pos = from.max(0) as f64;
    let mut cur: Option<f64> = None;
    loop {
        match cur {
            None => {
                if pos >= end {
                    break;
                }
                let hz = track.at(pos) as f64;
                if hz <= 0.0 {
                    pos += step;
                    continue;
                }
                let t = rate / hz;
                let m = loudest(&x, pos as i64, (pos + t) as i64 + 1, ((t * 0.08) as i64).max(1)) as f64;
                out.push(m);
                cur = Some(m);
            }
            Some(m) => {
                let hz = track.at(m) as f64;
                let t = if hz > 0.0 { rate / hz } else { 0.0 };
                let p = m + t;
                if hz <= 0.0 || track.at(p) <= 0.0 {
                    cur = None;
                    pos = (m + step).max(p);
                    continue;
                }
                if p >= end {
                    break;
                }
                // Within a seventh of a period of where the last one says it should be: it cannot slip to the
                // half-way point, where a soft, round wave is nearly as loud.
                let n = loudest(&x, (p - 0.15 * t).round() as i64, (p + 0.15 * t).round() as i64 + 1, ((t * 0.08) as i64).max(1)) as f64;
                let next = p + PULL * (n - p);
                out.push(next);
                cur = Some(next);
            }
        }
    }
    out
}

/// A piece of a note with one way of being stretched: from this frame of the result and this frame of the
/// recording on, `step` frames of the recording pass for each frame of the result.
struct Piece {
    out: f64,
    src: f64,
    step: f64,
}

/// How the frames of a note's new place answer to the frames it was sung in. A note made longer or shorter
/// changes only in what is sung; its consonants keep their length, unless there is no room for them.
fn pieces(track: &Track, n: &TuneNote) -> Vec<Piece> {
    let (s, e) = (n.s as usize, n.e as usize);
    let hop = track.hop.max(1);
    // Stretches of the recording that are all sung or all not: (first frame, sung).
    let mut runs: Vec<(usize, bool)> = Vec::new();
    let mut at = s;
    while at < e {
        let measure = (at + hop / 2) / hop;
        let sung = track.hz.get(measure).is_some_and(|hz| *hz > 0.0);
        if runs.last().is_none_or(|r| r.1 != sung) {
            runs.push((at, sung));
        }
        at = (measure * hop + hop - hop / 2).max(at + 1);
    }
    let length = |i: usize| (runs.get(i + 1).map_or(e, |r| r.0) - runs[i].0) as f64;
    let sung: f64 = (0..runs.len()).filter(|i| runs[*i].1).map(length).sum();
    let other = (e - s) as f64 - sung;
    let even = n.len as f64 / (e - s) as f64;
    let wide = if sung > 0.0 { (n.len as f64 - other) / sung } else { 0.0 };
    // Sung parts squeezed to less than a quarter: then everything gives way alike.
    let (sung_scale, other_scale) = if sung > 0.0 && wide >= 0.25 { (wide, 1.0) } else { (even, even) };
    let mut out = n.at as f64;
    let mut list = Vec::with_capacity(runs.len());
    for (i, (from, is_sung)) in runs.iter().enumerate() {
        let scale = if *is_sung { sung_scale } else { other_scale };
        list.push(Piece { out, src: *from as f64, step: 1.0 / scale });
        out += length(i) * scale;
    }
    list
}

/// One grain: around frame `to` of the result lies what was around frame `from` of the recording, `half` frames
/// to each side, at this strength.
struct Grain {
    to: f64,
    from: f64,
    half: f64,
    gain: f32,
}

/// What makes no sense is left out: a note outside the recording, one that is to be less than half or more than
/// twice as long as it was sung, one whose tone is no MIDI number, one that lies over the note before it. A project file is data from anywhere, and
/// a note of an hour or a thousand notes on one spot must cost nothing. In the order of where they lie now.
pub fn sane(notes: &[TuneNote], frames: usize) -> Vec<TuneNote> {
    let mut all: Vec<TuneNote> = notes
        .iter()
        .filter(|n| {
            let own = n.e.saturating_sub(n.s) as u64;
            let fits = n.e > n.s && n.e as usize <= frames && n.at as u64 + n.len as u64 <= frames as u64;
            let long = n.len as u64 * 2 + 2 >= own && n.len as u64 <= own * 2 + 2 && n.len > 0;
            // A tone is a MIDI number. The page's check (`checkTune`) drops what lies outside, and the two must agree:
            // a note that only one of them keeps is seen and not heard, or heard and not seen.
            let tones = (0.0..=127.0).contains(&n.was) && (0.0..=127.0).contains(&n.pitch);
            fits && long && tones && n.keep.is_finite() && n.gain_db.is_finite() && (n.pitch - n.was).abs() <= 24.0
        })
        .copied()
        .collect();
    all.sort_by_key(|n| (n.at, n.s));
    let mut out: Vec<TuneNote> = Vec::with_capacity(all.len());
    let (mut end, mut sung) = (0u64, 0u32);
    for n in all {
        // Two notes share neither a place in the song nor a piece of the recording.
        if (n.at as u64) < end || (!out.is_empty() && n.s < sung) {
            continue;
        }
        (end, sung) = (n.at as u64 + n.len as u64, n.e);
        out.push(n);
    }
    out
}

/// The notes that are worked on: those that make sense and are not as they were sung.
pub fn moved(notes: &[TuneNote], frames: usize) -> Vec<TuneNote> {
    sane(notes, frames).into_iter().filter(|n| !untouched(n)).collect()
}

/// One moved note as it sounds now: the frames from `at` to `at + len`, all channels side by side, before its
/// level and before it is joined to what lies around it. The slow part of the work; it depends on nothing but the
/// recording and this one note, so it can be kept while other notes move.
pub fn piece(src: &Sound, track: &Track, n: &TuneNote) -> Vec<f32> {
    let frames = src.frames();
    let ch = src.channels.max(1) as usize;
    let rate = src.rate as f32;
    let mixed;
    let mono: &[f32] = if ch == 1 {
        &src.data
    } else {
        mixed = src.mono().data;
        &mixed
    };
    let pad = (rate / LOW) as i64 * 2 + 8;
    let read = |c: usize, i: i64| if i >= 0 && (i as usize) < frames { src.data[i as usize * ch + c] } else { 0.0 };
    let mut grains: Vec<Grain> = Vec::new();
    let mut made: Vec<f32> = Vec::new();
    let mut out = vec![0f32; (n.len as usize).min(frames.saturating_sub(n.at as usize)) * ch];
    let (at, len) = (n.at as i64, n.len as i64);
    let bursts = marks(mono, track, n.s as i64 - pad, n.e as i64 + pad);
    let map = pieces(track, n);
    let place = |to: f64| {
        if to < at as f64 {
            n.s as f64 - (at as f64 - to)
        } else if to >= (at + len) as f64 {
            n.e as f64 + (to - (at + len) as f64)
        } else {
            let p = &map[map.partition_point(|p| p.out <= to).saturating_sub(1)];
            p.src + (to - p.out) * p.step
        }
    };
    grains.clear();
    let mut to = (at - pad / 2) as f64;
    // Where nothing is sung the grains are as long as the last period was, so the two kinds meet evenly.
    let mut plain = (rate * 0.005).round() as f64;
    while to < (at + len + pad / 2) as f64 {
        let from = place(to);
        let hz = track.at(from);
        if hz > 0.0 {
            let period = (rate / hz) as f64;
            let tone = hz_midi(hz);
            let wanted = n.pitch + n.keep.clamp(0.0, 1.0) * (tone - n.was);
            let ratio = 2f64.powf(((wanted - tone) / 12.0) as f64).clamp(0.25, 4.0);
            let k = bursts.partition_point(|m| *m < from);
            let near = [k.checked_sub(1), Some(k)].into_iter().flatten().filter_map(|i| bursts.get(i)).copied().min_by(|a, b| (a - from).abs().total_cmp(&(b - from).abs()));
            let burst = near.filter(|m| (m - from).abs() <= period).unwrap_or(from.round());
            // More bursts in a second carry more power: the level is brought back to what it was.
            grains.push(Grain { to, from: burst, half: period, gain: (1.0 / ratio).sqrt() as f32 });
            to += period / ratio;
            plain = period.round().clamp((rate * 0.002) as f64, (rate * 0.01) as f64);
        } else {
            // On whole frames, a whole number of frames apart: these grains add up to exactly what was there.
            let centre = to.round();
            grains.push(Grain { to: centre, from: place(centre).round(), half: plain, gain: 1.0 });
            to = centre + plain;
        }
    }
    let first = at - pad;
    let width = (len + 2 * pad) as usize;
    let (from, until) = (at as usize, ((at + len) as usize).min(frames));
    for c in 0..ch {
        made.clear();
        made.resize(width, 0.0);
        for g in &grains {
            let (a, b) = ((g.to - g.half).ceil() as i64, (g.to + g.half).floor() as i64);
            for i in a.max(first)..=b.min(first + width as i64 - 1) {
                let d = i as f64 - g.to;
                let weight = 0.5 + 0.5 * (std::f64::consts::PI * d / g.half).cos();
                let pos = g.from + d;
                let whole = pos.floor();
                let (j, t) = (whole as i64, (pos - whole) as f32);
                let v = if t == 0.0 { read(c, j) } else { between(read(c, j - 1), read(c, j), read(c, j + 1), read(c, j + 2), t) };
                made[(i - first) as usize] += g.gain * weight as f32 * v;
            }
        }
        for i in from..until {
            out[(i - from) * ch + c] = made[(i as i64 - first) as usize];
        }
    }
    out
}

/// The recording with these notes in it. `notes` as `moved` gives them, `pieces` as `piece` made them, one each.
pub fn lay(src: &Sound, notes: &[TuneNote], pieces: &[&[f32]]) -> Sound {
    let frames = src.frames();
    let ch = src.channels.max(1) as usize;
    let rate = src.rate as f32;
    // Three milliseconds in which the recording gives way to the moved note and takes over again.
    let edge = ((rate * 0.003) as usize).max(8) as f32;
    let share = |n: usize, from: usize, to: usize| {
        let d = (n - from).min(to - 1 - n) as f32;
        if d < edge { 0.5 - 0.5 * (std::f32::consts::PI * (d + 0.5) / edge).cos() } else { 1.0 }
    };
    let mut out = src.data.clone();
    // What stays of the recording: nothing where a moved note was, and nothing where one lies now.
    for n in notes {
        for (from, to) in [(n.s as usize, (n.e as usize).min(frames)), (n.at as usize, (n.at as usize + n.len as usize).min(frames))] {
            for i in from..to {
                let stays = 1.0 - share(i, from, to);
                out[i * ch..(i + 1) * ch].iter_mut().for_each(|v| *v *= stays);
            }
        }
    }
    for (n, piece) in notes.iter().zip(pieces) {
        let level = crate::dsp::db_gain(n.gain_db.clamp(-60.0, 24.0));
        let (from, until) = (n.at as usize, (n.at as usize + n.len as usize).min(frames));
        for i in from..until.min(from + piece.len() / ch) {
            let k = share(i, from, until) * level;
            for c in 0..ch {
                out[i * ch + c] += piece[(i - from) * ch + c] * k;
            }
        }
    }
    Sound { rate: src.rate, channels: src.channels, data: out }
}

/// The recording with these notes moved to their new tone, place, length and level. Everything else in it, and
/// every note that is as it was sung, comes back sample for sample. As long as the recording, at its rate.
/// Slow work, never for the sound thread; `track` is the pitch of this same recording.
pub fn retune(src: &Sound, track: &Track, notes: &[TuneNote]) -> Sound {
    let notes = moved(notes, src.frames());
    if notes.is_empty() || track.hop == 0 {
        return src.clone();
    }
    let pieces: Vec<Vec<f32>> = notes.iter().map(|n| piece(src, track, n)).collect();
    lay(src, &notes, &pieces.iter().map(|p| p.as_slice()).collect::<Vec<_>>())
}

/// Another pitch for a sound that arrives sample by sample, in stereo. Both sides are cut at the same places.
/// What comes out is `latency` frames behind what went in: a grain cannot be laid down before all of it is here.
pub struct Shifter {
    ring: [Vec<f32>; 2],
    made: [Vec<f32>; 2],
    mask: usize,
    /// Samples taken so far.
    taken: u64,
    delay: usize,
    /// The longest a grain reaches to one side: a period of the lowest tone.
    cap: f64,
    /// The last burst that was found, and whether there is one.
    burst: f64,
    found: bool,
    /// Where the next grain is laid down.
    next: f64,
    plain: f64,
}

impl Shifter {
    pub fn latency(rate: f32) -> usize {
        (rate / LOW * 2.15) as usize + 4
    }
    pub fn new(rate: f32) -> Shifter {
        let len = ((rate * 0.12) as usize).next_power_of_two();
        Shifter {
            ring: [vec![0.0; len], vec![0.0; len]], made: [vec![0.0; len], vec![0.0; len]], mask: len - 1, taken: 0, delay: Shifter::latency(rate), cap: (rate / LOW) as f64,
            burst: 0.0, found: false, next: 0.0, plain: (rate * 0.004).round() as f64,
        }
    }
    pub fn reset(&mut self) {
        self.ring.iter_mut().chain(self.made.iter_mut()).for_each(|v| v.fill(0.0));
        (self.taken, self.found, self.next, self.burst) = (0, false, 0.0, 0.0);
    }
    /// Takes one frame and gives one back. `period`: the samples in one period of the voice now, 0 when nothing
    /// is sung. `ratio`: how much higher it is to sound (2 is an octave up). `size`: how much smaller the mouth
    /// is to sound (1 as it is, above 1 smaller, below 1 bigger).
    #[inline]
    pub fn run(&mut self, left: f32, right: f32, period: f32, ratio: f32, size: f32) -> (f32, f32) {
        let mask = self.mask;
        let i = self.taken as usize & mask;
        self.ring[0][i] = left;
        self.ring[1][i] = right;
        self.taken += 1;
        let due = self.taken as f64 - self.delay as f64 + self.cap;
        while self.next <= due {
            self.grain(period, ratio, size);
        }
        let Some(n) = (self.taken - 1).checked_sub(self.delay as u64) else { return (0.0, 0.0) };
        let j = n as usize & mask;
        let out = (self.made[0][j], self.made[1][j]);
        self.made[0][j] = 0.0;
        self.made[1][j] = 0.0;
        out
    }
    fn grain(&mut self, period: f32, ratio: f32, size: f32) {
        let mask = self.mask;
        let (ratio, size) = (ratio.clamp(0.5, 2.0) as f64, size.clamp(0.5, 2.0) as f64);
        let (to, from, half, step, gain);
        if period > 0.0 {
            let t = (period as f64).clamp(8.0, self.cap);
            let (l, r) = (&self.ring[0], &self.ring[1]);
            let x = |i: i64| l[i as usize & mask] + r[i as usize & mask];
            let reach = ((t * 0.08) as i64).max(1);
            if !self.found || self.burst < self.next - 3.0 * t {
                self.burst = loudest(&x, (self.next - t) as i64, self.next as i64 + 1, reach) as f64;
                self.found = true;
            }
            // The newest burst that does not lie after the place the grain goes to.
            loop {
                let p = self.burst + t;
                if p > self.next {
                    break;
                }
                let n = loudest(&x, (p - 0.15 * t).round() as i64, (p + 0.15 * t).round() as i64 + 1, reach) as f64;
                self.burst = p + PULL * (n - p);
            }
            to = self.next;
            from = self.burst;
            half = (t / size).min(self.cap);
            step = size;
            // More bursts in a second carry more power, shorter grains less: the level is brought back.
            gain = (size / ratio).sqrt() as f32;
            self.next += t / ratio;
            self.plain = t.clamp(self.cap * 0.1, self.cap * 0.6).round();
        } else {
            // On whole frames, a whole number of frames apart: these grains add up to exactly what came in.
            to = self.next.round();
            from = to;
            half = self.plain;
            step = 1.0;
            gain = 1.0;
            self.next = to + self.plain;
            self.found = false;
        }
        let (a, b) = ((to - half).ceil() as i64, (to + half).floor() as i64);
        for n in a..=b {
            let d = n as f64 - to;
            let weight = gain * (0.5 + 0.5 * (std::f64::consts::PI * d / half).cos()) as f32;
            let pos = from + d * step;
            let whole = pos.floor();
            let (j, t) = (whole as i64, (pos - whole) as f32);
            let k = n as usize & mask;
            for side in 0..2 {
                let ring = &self.ring[side];
                let at = |i: i64| ring[i as usize & mask];
                let v = if t == 0.0 { at(j) } else { between(at(j - 1), at(j), at(j + 1), at(j + 2), t) };
                self.made[side][k] += weight * v;
            }
        }
    }
}
