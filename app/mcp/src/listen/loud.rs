//! How loud a recording is, as broadcasters measure it (ITU-R BS.1770: K-weighting, blocks of 400 ms, two
//! gates), and how high its peaks really go between the samples.
use vodkadaw_engine::Sound;

/// Two poles and two zeros, run over one channel.
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}
impl Biquad {
    fn run(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// The two filters of K-weighting for any sample rate: a shelf that lifts the highs as a head does, and a high
/// pass that takes out what nobody hears.
fn k_weighting(rate: f64) -> [Biquad; 2] {
    let (f0, gain, q) = (1681.974450955533, 3.999843853973347, 0.7071752369554196);
    let k = (std::f64::consts::PI * f0 / rate).tan();
    let vh = 10f64.powf(gain / 20.0);
    let vb = vh.powf(0.4996667741545416);
    let a0 = 1.0 + k / q + k * k;
    let shelf = Biquad { b: [(vh + vb * k / q + k * k) / a0, 2.0 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0], a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0], z: [0.0; 2] };
    let (f0, q) = (38.13547087602444, 0.5003270373238773);
    let k = (std::f64::consts::PI * f0 / rate).tan();
    let a0 = 1.0 + k / q + k * k;
    let high = Biquad { b: [1.0, -2.0, 1.0], a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0], z: [0.0; 2] };
    [shelf, high]
}

pub struct Loudness {
    /// Of the whole, quiet parts left out as the standard says. LUFS.
    pub integrated: f64,
    /// The loudest three seconds.
    pub short_max: f64,
    /// One value for every second: the three seconds that end there. For loudness over time.
    pub short: Vec<f64>,
    /// Between the quiet and the loud parts (10th to 95th percentile of the three-second values), in LU.
    pub range: f64,
}

fn lufs(mean_square: f64) -> f64 {
    if mean_square > 0.0 { -0.691 + 10.0 * mean_square.log10() } else { -120.0 }
}

pub fn loudness(sound: &Sound) -> Loudness {
    let (ch, rate) = (sound.channels.max(1) as usize, sound.rate as f64);
    let frames = sound.frames();
    // The weighted signal's power, summed over the channels, in pieces of 100 ms.
    let piece = (rate / 10.0) as usize;
    let mut power = vec![0f64; frames / piece.max(1)];
    for c in 0..ch {
        let mut filters = k_weighting(rate);
        for (i, sum) in power.iter_mut().enumerate() {
            for f in i * piece..(i + 1) * piece {
                let shelved = filters[0].run(sound.data[f * ch + c] as f64);
                let y = filters[1].run(shelved);
                *sum += y * y;
            }
        }
    }
    let window = |from: usize, n: usize| power[from..from + n].iter().sum::<f64>() / (n * piece) as f64;
    let blocks: Vec<f64> = (0..power.len().saturating_sub(3)).map(|i| window(i, 4)).collect();
    let loud: Vec<f64> = blocks.iter().copied().filter(|b| lufs(*b) > -70.0).collect();
    let integrated = if loud.is_empty() {
        -120.0
    } else {
        let gate = lufs(loud.iter().sum::<f64>() / loud.len() as f64) - 10.0;
        let kept: Vec<f64> = loud.iter().copied().filter(|b| lufs(*b) > gate).collect();
        if kept.is_empty() { -120.0 } else { lufs(kept.iter().sum::<f64>() / kept.len() as f64) }
    };
    let short: Vec<f64> = (0..power.len().saturating_sub(29)).step_by(10).map(|i| lufs(window(i, 30))).collect();
    let short_max = short.iter().copied().fold(-120.0, f64::max);
    let mut heard: Vec<f64> = short.iter().copied().filter(|s| *s > integrated - 20.0).collect();
    heard.sort_by(f64::total_cmp);
    let at = |share: f64| heard.get(((heard.len() as f64 - 1.0) * share).round() as usize).copied().unwrap_or(integrated);
    Loudness { integrated, short_max, short, range: if heard.len() < 2 { 0.0 } else { at(0.95) - at(0.10) } }
}

/// The highest level of the curve that the samples describe, not only of the samples themselves: what a
/// converter or an MP3 will reach. Four points between every two samples, from the eight samples around them.
pub fn true_peak(sound: &Sound) -> f32 {
    const TAPS: isize = 4;
    let ch = sound.channels.max(1) as usize;
    let frames = sound.frames() as isize;
    // The weights of a sinc under a Hann window, for the three places between two samples.
    let weights: Vec<[f32; 8]> = (1..4)
        .map(|phase| {
            let shift = phase as f64 / 4.0;
            let mut w = [0f32; 8];
            for (i, k) in (-TAPS + 1..=TAPS).enumerate() {
                let x = k as f64 - shift;
                let sinc = if x == 0.0 { 1.0 } else { (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x) };
                let hann = 0.5 * (1.0 + (std::f64::consts::PI * x / TAPS as f64).cos());
                w[i] = (sinc * hann) as f32;
            }
            w
        })
        .collect();
    let mut peak = sound.peak();
    for c in 0..ch {
        let at = |f: isize| if f < 0 || f >= frames { 0.0 } else { sound.data[f as usize * ch + c] };
        for f in 0..frames {
            // Only where the samples are near the top can the curve between them go over it.
            if at(f).abs() < peak * 0.5 {
                continue;
            }
            for w in &weights {
                let v: f32 = (0..8).map(|i| w[i] * at(f + i as isize - TAPS + 1)).sum();
                peak = peak.max(v.abs());
            }
        }
    }
    peak
}

pub fn db(level: f32) -> f64 {
    if level > 0.0 { 20.0 * (level as f64).log10() } else { -120.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f64, level: f64, seconds: f64) -> Sound {
        let rate = 48_000u32;
        let data = (0..(seconds * rate as f64) as usize).flat_map(|i| [(level * (std::f64::consts::TAU * hz * i as f64 / rate as f64).sin()) as f32; 2]).collect();
        Sound::new(rate, 2, data)
    }

    #[test]
    fn a_sine_measures_what_the_standard_says() {
        // 997 Hz at full scale in both channels is -3.01 + 3.01 - 0.691 + the filter's 0.69 at 1 kHz: about 0 LUFS.
        let full = loudness(&sine(997.0, 1.0, 5.0));
        assert!((full.integrated - 0.0).abs() < 0.2, "{}", full.integrated);
        let quiet = loudness(&sine(997.0, 0.1, 5.0));
        assert!((quiet.integrated + 20.0).abs() < 0.2, "{}", quiet.integrated);
        assert!(quiet.range < 0.5 && (quiet.short_max - quiet.integrated).abs() < 0.3);
        // Low notes count for less than they measure.
        assert!(loudness(&sine(40.0, 0.1, 5.0)).integrated < -25.0);
        assert_eq!(loudness(&Sound::new(48_000, 2, vec![0.0; 96_000])).integrated, -120.0);
    }

    #[test]
    fn the_curve_between_samples_goes_higher_than_they_do() {
        // A sine at a quarter of the rate, sampled 45 degrees off its tops: every sample is 0.707, the curve reaches 1.
        let data: Vec<f32> = (0..4800).flat_map(|i| [(std::f64::consts::TAU * (i as f64 / 4.0 + 0.125)).sin() as f32; 2]).collect();
        let sound = Sound::new(48_000, 2, data);
        assert!((sound.peak() - 0.7071).abs() < 0.001);
        let real = true_peak(&sound);
        assert!((0.95..1.06).contains(&real), "{real}");
    }
}
