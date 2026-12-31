//! Makes a sound longer or shorter without moving its pitch, and moves its pitch without changing its length.
//!
//! It works in time, not in frequencies: the sound is cut into overlapping pieces of a twentieth of a second, and
//! each piece is laid where it fits the one before it best. That keeps a drum's attack as sharp as it was, where
//! a method that works on the spectrum smears it. Hits are looked for first. Each hit is copied as it is to the
//! place where it belongs, and only what lies between two hits is stretched: no piece is ever cut through a hit,
//! and no hit sounds twice.
//!
//! This is slow work (a few hundredths of a second for ten seconds of sound). It runs where plans are compiled,
//! never in the sound thread; the bank keeps the result.
use crate::sound::Sound;

/// The sound with exactly `frames` frames and its pitch moved by `semitones`. With 0 semitones the pitch stays.
pub fn fit(sound: &Sound, frames: usize, semitones: f32) -> Sound {
    let ch = sound.channels.max(1) as usize;
    let n = sound.frames();
    if n < 2 || frames == 0 {
        return Sound { rate: sound.rate, channels: sound.channels, data: vec![0.0; frames * ch] };
    }
    let semitones = if semitones.is_finite() { semitones.clamp(-24.0, 24.0) } else { 0.0 };
    // A higher pitch is a longer sound read faster: stretch to that length first, then read it at the new speed.
    let between = if semitones == 0.0 { frames } else { ((frames as f64 * 2f64.powf(semitones as f64 / 12.0)).round() as usize).max(2) };
    let data = if between == n { sound.data[..n * ch].to_vec() } else { stretch(sound, between) };
    let data = if between == frames { data } else { resample(&data, ch, frames) };
    Sound { rate: sound.rate, channels: sound.channels, data }
}

/// Where the hits of a sound begin, in frames, each a little before its attack. A hit is a sudden rise: the
/// loudness of four milliseconds stands more than three times above everything in the 20 ms before it, either
/// of the sound itself or of its change from sample to sample (which shows a hat over a loud bass).
pub fn hits(mono: &[f32], rate: u32) -> Vec<usize> {
    let hop = ((rate as usize) / 250).max(8);
    let count = mono.len() / hop;
    let mut loud = vec![0f32; count];
    let mut sharp = vec![0f32; count];
    for i in 0..count {
        let part = &mono[i * hop..(i + 1) * hop];
        loud[i] = part.iter().map(|v| v * v).sum();
        sharp[i] = part.windows(2).map(|w| (w[1] - w[0]) * (w[1] - w[0])).sum();
    }
    // What is 50 dB under the loudest part is no hit, however suddenly it comes.
    let floor = |all: &[f32]| all.iter().fold(0f32, |m, v| m.max(*v)) * 1e-5 + 1e-12;
    let (floor_loud, floor_sharp) = (floor(&loud), floor(&sharp));
    let apart = (rate as usize * 60 / 1000) / hop;
    let before = (rate as usize * 15 / 10_000).max(1);
    let mut out: Vec<usize> = Vec::new();
    let mut last = 0usize;
    for i in 1..count {
        if !out.is_empty() && i < last + apart.max(1) {
            continue;
        }
        let past = |all: &[f32]| all[i.saturating_sub(5)..i].iter().fold(0f32, |m, v| m.max(*v));
        let by_change = sharp[i] > 9.0 * past(&sharp) + floor_sharp;
        if !by_change && loud[i] <= 9.0 * past(&loud) + floor_loud {
            continue;
        }
        // The attack to the sample: the first sample that reaches a fifth of what the hit reaches at once. For a
        // hit that showed in the change between samples, that change is looked at: a bass below it may stand
        // higher than the hit itself, and would be taken for its start.
        let (from, to) = (((i - 1) * hop).max(1), ((i + 2) * hop).min(mono.len()));
        let size = |k: usize| if by_change { (mono[k] - mono[k - 1]).abs() } else { mono[k].abs() };
        let top = (i * hop..to).map(size).fold(0f32, f32::max);
        let at = (from..to).find(|k| size(*k) >= top * 0.2).unwrap_or(i * hop);
        let at = at.saturating_sub(before);
        if at > 0 && out.last().is_none_or(|l| at > *l + hop) {
            out.push(at);
            last = i;
        }
    }
    out
}

/// The sound with `frames` frames and the pitch it had. Interleaved samples come back.
fn stretch(sound: &Sound, frames: usize) -> Vec<f32> {
    let ch = sound.channels.max(1) as usize;
    let n = sound.frames();
    let mono: Vec<f32> = sound.data[..n * ch].chunks_exact(ch).map(|f| f.iter().sum::<f32>() / ch as f32).collect();
    let scale = frames as f64 / n as f64;
    // Places that stay fixed: the start, every hit, the end. (in the sound, in the result)
    let mut marks: Vec<(usize, usize)> = vec![(0, 0)];
    for hit in hits(&mono, sound.rate) {
        let to = (hit as f64 * scale).round() as usize;
        let (a, b) = marks[marks.len() - 1];
        // Hits that fall on top of each other in a much shortened sound: the later one is not kept apart.
        if hit >= a + 64 && to >= b + 64 && hit + 64 <= n && to + 64 <= frames {
            marks.push((hit, to));
        }
    }
    marks.push((n, frames));
    let mut out = vec![0f32; frames * ch];
    let keep = sound.rate as usize * 40 / 1000;
    for pair in marks.windows(2) {
        let ((a, to_a), (b, to_b)) = (pair[0], pair[1]);
        // The attack as it is. Half of a short stretch at most, so that some sound is left to make the length.
        let same = keep.min((b - a) / 2).min((to_b - to_a) / 2);
        out[to_a * ch..(to_a + same) * ch].copy_from_slice(&sound.data[a * ch..(a + same) * ch]);
        lay(&sound.data, &mono, ch, sound.rate, (a + same, b), &mut out, (to_a + same, to_b));
    }
    out
}

/// Fills `out[to.0..to.1]` from `data[from.0..from.1]`: overlapping pieces, each laid where it carries on best
/// from the one before. The first piece starts exactly at `from.0`, and the end turns into the sound just before
/// `from.1`, so the result joins what lies before and after it.
fn lay(data: &[f32], mono: &[f32], ch: usize, rate: u32, from: (usize, usize), out: &mut [f32], to: (usize, usize)) {
    let (len_in, len_out) = (from.1 - from.0, to.1 - to.0);
    if len_out == 0 {
        return;
    }
    if len_in == len_out {
        out[to.0 * ch..to.1 * ch].copy_from_slice(&data[from.0 * ch..from.1 * ch]);
        return;
    }
    let piece = (rate as usize / 20).min(len_in).min(len_out) & !1;
    if piece < 32 {
        // Too short to cut into pieces: read it faster or slower. A few milliseconds at another pitch are not heard.
        for i in 0..len_out {
            let at = if len_out > 1 { i as f64 * (len_in.saturating_sub(1)) as f64 / (len_out - 1) as f64 } else { 0.0 };
            let (k, f) = (at as usize, (at - at.floor()) as f32);
            for c in 0..ch {
                let a = if len_in == 0 { 0.0 } else { data[(from.0 + k.min(len_in - 1)) * ch + c] };
                let b = if len_in == 0 { 0.0 } else { data[(from.0 + (k + 1).min(len_in - 1)) * ch + c] };
                out[(to.0 + i) * ch + c] = a + (b - a) * f;
            }
        }
        return;
    }
    let hop = piece / 2;
    let reach = (rate as usize * 12 / 1000).max(1);
    let last_at = len_out - piece;
    // A result of one piece only still has to begin at the start and come to the end: two pieces, faded across.
    let count = if last_at == 0 { 2 } else { last_at.div_ceil(hop) + 1 };
    // `done`: how far the result is written. `src`: where in the sound the piece before this one was taken from.
    let (mut done, mut src, mut at_before) = (0usize, from.0, 0usize);
    for k in 0..count {
        let at = (k * hop).min(last_at);
        let take = if k == 0 {
            from.0
        } else {
            // What would follow the piece before if nothing were changed, and where the stretch wants to be.
            let goes_on = src + (at - at_before);
            let wanted = if last_at == 0 { from.1 - piece } else { from.0 + (at as f64 * (len_in - piece) as f64 / last_at as f64).round() as usize };
            best(mono, goes_on, wanted, reach, done - at, (from.0, from.1 - piece))
        };
        // Over what is already written the new piece fades in while the old one fades out; the rest is copied.
        let over = done - at;
        for i in 0..piece {
            let fade = if i < over { 0.5 - 0.5 * (std::f32::consts::PI * (i as f32 + 0.5) / over as f32).cos() } else { 1.0 };
            for c in 0..ch {
                let new = data[(take + i) * ch + c];
                let o = &mut out[(to.0 + at + i) * ch + c];
                *o = if i < over { *o + (new - *o) * fade } else { new };
            }
        }
        (done, src, at_before) = (at + piece, take, at);
    }
    // The last piece lies where it fits its neighbour, so it seldom ends on the very sample before what follows
    // (the next hit, or the end). The last 3 ms turn into the sound's own last 3 ms. A longer fade here would make
    // a held bass dip where the two disagree; one this short is hidden by the hit that comes right after it.
    let join = (rate as usize * 3 / 1000).min(len_in).min(len_out);
    for i in 0..join {
        let fade = (i as f32 + 0.5) / join as f32;
        for c in 0..ch {
            let o = &mut out[(to.1 - join + i) * ch + c];
            *o += (data[(from.1 - join + i) * ch + c] - *o) * fade;
        }
    }
}

/// The place near `wanted` (within `reach`, inside `inside`) where the sound looks most like it does at
/// `goes_on`, compared over `len` samples. First coarsely, every fourth place and every fourth sample, then exactly.
fn best(mono: &[f32], goes_on: usize, wanted: usize, reach: usize, len: usize, inside: (usize, usize)) -> usize {
    if goes_on >= mono.len() {
        return wanted.clamp(inside.0, inside.1);
    }
    let len = len.min(mono.len().saturating_sub(goes_on)).max(1);
    let (low, high) = (wanted.saturating_sub(reach).max(inside.0), (wanted + reach).min(inside.1));
    if low >= high {
        return low.min(inside.1).max(inside.0);
    }
    // If the sound may simply go on, nothing fits better than that.
    if goes_on >= low && goes_on <= high {
        return goes_on;
    }
    let like = |place: usize, stride: usize| -> f32 {
        let (mut both, mut own) = (0f32, 1e-9f32);
        let mut i = 0;
        while i < len && place + i < mono.len() {
            let v = mono[place + i];
            both += v * mono[goes_on + i];
            own += v * v;
            i += stride;
        }
        both / own.sqrt()
    };
    let mut found = (low, f32::MIN);
    let mut place = low;
    while place <= high {
        let l = like(place, 4);
        if l > found.1 {
            found = (place, l);
        }
        place += 4;
    }
    let mut exact = (found.0, f32::MIN);
    for place in found.0.saturating_sub(3).max(low)..=(found.0 + 3).min(high) {
        let l = like(place, 1);
        if l > exact.1 {
            exact = (place, l);
        }
    }
    exact.0
}

/// The same sound in `frames` frames: read faster or slower, so its pitch moves with its length. Each new sample
/// is a weighted mean of its neighbours (a windowed sinc, twelve crossings to each side); when the sound is read
/// faster, the weights reach wider and take away what the new rate cannot hold.
fn resample(data: &[f32], ch: usize, frames: usize) -> Vec<f32> {
    let n = data.len() / ch;
    let step = n as f64 / frames as f64;
    let cut = (1.0 / step).min(1.0);
    const SIDE: f64 = 12.0;
    const FINE: usize = 256;
    // The weight for a distance, 256 entries to each crossing.
    let table: Vec<f32> = (0..=(SIDE as usize * FINE))
        .map(|i| {
            let t = i as f64 / FINE as f64;
            let sinc = if t == 0.0 { 1.0 } else { (std::f64::consts::PI * t).sin() / (std::f64::consts::PI * t) };
            (sinc * (0.5 + 0.5 * (std::f64::consts::PI * t / SIDE).cos())) as f32
        })
        .collect();
    let wide = (SIDE / cut).ceil() as isize;
    let mut out = vec![0f32; frames * ch];
    let mut sum = [0f32; 8];
    for i in 0..frames {
        let centre = i as f64 * step;
        let first = centre.floor() as isize - wide + 1;
        let mut weight = 0f32;
        sum[..ch.min(8)].fill(0.0);
        for j in first.max(0)..(first + 2 * wide).min(n as isize) {
            let t = ((j as f64 - centre).abs() * cut * FINE as f64) as usize;
            if t >= table.len() {
                continue;
            }
            let w = table[t];
            weight += w;
            for c in 0..ch.min(8) {
                sum[c] += data[j as usize * ch + c] * w;
            }
        }
        for c in 0..ch.min(8) {
            out[i * ch + c] = if weight.abs() > 1e-6 { sum[c] / weight } else { 0.0 };
        }
    }
    out
}
