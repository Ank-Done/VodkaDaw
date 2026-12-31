//! What happens when: where the hits fall against the grid, and whether kick and bass fight for the low end.
use vodkadaw_engine::Sound;
use vodkadaw_engine::model::{PPQ, STEP};

/// The level of the sound mixed to one channel, one value for every `hop` samples (root of the mean square).
fn envelope(samples: &[f32], hop: usize) -> Vec<f32> {
    samples.chunks(hop).map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt()).collect()
}

pub struct Timing {
    pub onsets: usize,
    /// Half of the hits are nearer to the grid than this, in milliseconds.
    pub median_ms: f64,
    /// The share of hits within 20 ms of a grid line.
    pub on_grid: f64,
    pub per_bar: f64,
}

/// Finds the moments where the sound rises sharply and measures each against the nearest sixteenth, with the
/// song's swing taken into account. `start` is the tick at which the recording begins.
pub fn timing(sound: &Sound, bpm: f64, swing: f64, beats_per_bar: u32, start: u32) -> Timing {
    let hop = (sound.rate as usize / 375).max(1); // 2.7 ms: finer than any ear
    let env = envelope(&sound.mono().data, hop);
    let top = env.iter().copied().fold(0f32, f32::max);
    let floor = top * 0.02;
    let seconds_per_tick = 60.0 / bpm / PPQ as f64;
    let mut found = Vec::new();
    let mut last = 0usize;
    for i in 0..env.len() {
        // What was 5 to 20 ms earlier; before the recording began there was silence.
        let before = (2..8).map(|k| if i >= k { env[i - k] } else { 0.0 }).sum::<f32>() / 6.0;
        // A rise to more than double within 5 ms, well above the noise, and not within 60 ms of the hit before.
        if env[i] > floor && env[i] > before * 2.0 + floor && (found.is_empty() || i - last > 22) {
            found.push(i.saturating_sub(1) as f64 * hop as f64 / sound.rate as f64);
            last = i;
        }
    }
    let late = |step: i64| if step.rem_euclid(2) == 1 { STEP as f64 / 3.0 * swing } else { 0.0 };
    let mut off: Vec<f64> = found
        .iter()
        .map(|at| {
            let tick = start as f64 + at / seconds_per_tick;
            let near = (tick / STEP as f64).round() as i64;
            (near - 1..=near + 1).map(|s| ((tick - (s as f64 * STEP as f64 + late(s))) * seconds_per_tick * 1000.0).abs()).fold(f64::MAX, f64::min)
        })
        .collect();
    off.sort_by(f64::total_cmp);
    let bars = sound.seconds() / (60.0 / bpm * beats_per_bar as f64);
    Timing { onsets: off.len(), median_ms: off.get(off.len() / 2).copied().unwrap_or(0.0), on_grid: if off.is_empty() { 1.0 } else { off.iter().filter(|o| **o <= 20.0).count() as f64 / off.len() as f64 }, per_bar: if bars > 0.0 { off.len() as f64 / bars } else { 0.0 } }
}

/// What is below about 120 Hz of a sound, as its level every 10 ms. Two simple low passes in a row.
fn lows(sound: &Sound) -> Vec<f32> {
    let mono = sound.mono();
    let k = 1.0 - (-std::f32::consts::TAU * 120.0 / sound.rate as f32).exp();
    let (mut a, mut b) = (0f32, 0f32);
    let low: Vec<f32> = mono.data.iter().map(|x| {
        a += k * (x - a);
        b += k * (a - b);
        b
    }).collect();
    envelope(&low, (sound.rate as usize / 100).max(1))
}

pub struct Masking {
    /// Of the moments in which the kick sounds: the share in which the bass is as loud as it in the lows.
    pub share: f64,
    /// The bass's low end against the kick's, in dB, while the kick sounds.
    pub bass_over_kick_db: f64,
}

/// `kick` alone and `both` together, rendered through the same mixer: the bass is what `both` has more. So a
/// ducker on the bass that listens to the kick is heard at work.
pub fn masking(kick: &Sound, both: &Sound) -> Option<Masking> {
    let frames = kick.frames().min(both.frames());
    let ch = kick.channels as usize;
    let bass = Sound::new(kick.rate, kick.channels, (0..frames * ch).map(|i| both.data[i] - kick.data[i]).collect());
    let (k, b) = (lows(kick), lows(&bass));
    let top = k.iter().copied().fold(0f32, f32::max);
    if top <= 1e-5 || b.iter().copied().fold(0f32, f32::max) <= 1e-5 {
        return None;
    }
    let hit: Vec<usize> = (0..k.len().min(b.len())).filter(|i| k[*i] > top * 0.25).collect();
    if hit.is_empty() {
        return None;
    }
    let clash = hit.iter().filter(|i| b[**i] >= k[**i] * 0.5).count();
    let (ks, bs): (f64, f64) = hit.iter().fold((0.0, 0.0), |(ks, bs), i| (ks + (k[*i] as f64).powi(2), bs + (b[*i] as f64).powi(2)));
    Some(Masking { share: clash as f64 / hit.len() as f64, bass_over_kick_db: 10.0 * (bs.max(1e-12) / ks.max(1e-12)).log10() })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Clicks of a low tone at the given seconds.
    fn hits(at: &[f64], hz: f32, level: f32, seconds: f64) -> Sound {
        let rate = 48_000u32;
        let mut data = vec![0f32; (seconds * rate as f64) as usize];
        for start in at {
            let from = (start * rate as f64) as usize;
            for i in 0..4800.min(data.len().saturating_sub(from)) {
                data[from + i] += level * (std::f32::consts::TAU * hz * i as f32 / rate as f32).sin() * (-(i as f32) / 1200.0).exp();
            }
        }
        Sound::new(rate, 1, data)
    }

    #[test]
    fn hits_on_the_grid_are_on_the_grid_and_late_ones_are_late() {
        // 120 BPM: a sixteenth is 125 ms.
        let straight = timing(&hits(&[0.0, 0.5, 1.0, 1.5, 1.625], 200.0, 0.8, 2.0), 120.0, 0.0, 4, 0);
        assert_eq!(straight.onsets, 5);
        assert!(straight.median_ms < 6.0 && straight.on_grid == 1.0, "{} {}", straight.median_ms, straight.on_grid);
        let late = timing(&hits(&[0.04, 0.54, 1.04, 1.54], 200.0, 0.8, 2.0), 120.0, 0.0, 4, 0);
        assert!((late.median_ms - 40.0).abs() < 6.0 && late.on_grid == 0.0, "{}", late.median_ms);
        // With full swing the off sixteenths come 41.7 ms late, and that is on the grid.
        let swung = timing(&hits(&[0.0, 0.125 + 0.0417, 0.25], 200.0, 0.8, 1.0), 120.0, 1.0, 4, 0);
        assert!(swung.median_ms < 6.0, "{}", swung.median_ms);
    }

    #[test]
    fn a_bass_under_the_kick_is_found() {
        let kick = hits(&[0.0, 0.5, 1.0, 1.5], 55.0, 0.8, 2.0);
        let with = |bass: Sound| Sound::new(48_000, 1, kick.data.iter().zip(&bass.data).map(|(a, b)| a + b).collect());
        let together = masking(&kick, &with(hits(&[0.0, 0.5, 1.0, 1.5], 60.0, 0.8, 2.0))).expect("both sound");
        assert!(together.share > 0.8, "{}", together.share);
        let apart = masking(&kick, &with(hits(&[0.25, 0.75, 1.25, 1.75], 60.0, 0.8, 2.0))).expect("both sound");
        assert!(apart.share < 0.2, "{}", apart.share);
        assert!(masking(&kick, &with(hits(&[], 60.0, 0.8, 2.0))).is_none(), "no bass, no fight");
    }
}
