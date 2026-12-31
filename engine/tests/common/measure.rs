//! Looking at a sound with numbers, since nobody can listen while the tests run: how loud it is to an ear, how
//! long, which note, how bright, and how far two sounds are from each other.
#![allow(dead_code)]
use vodkadaw_engine::model::*;
use vodkadaw_engine::{render, Bank, Preset, Sound};

pub const RATE: f32 = 48_000.0;
pub const BANDS: usize = 10;

#[derive(Debug, Clone)]
pub struct Look {
    pub peak_db: f32,
    /// The loudest tenth of a second (drums) or 0.4 s (held sounds), weighted the way an ear weighs (BS.1770).
    pub loud_db: f32,
    /// Until it stays 60 dB under its peak.
    pub seconds: f32,
    /// Until it first reaches nine tenths of its peak.
    pub attack_ms: f32,
    pub pitch_hz: Option<f32>,
    pub centroid_hz: f32,
    /// The energy of each octave from 31 Hz to 16 kHz, in dB under the whole.
    pub bands: [f32; BANDS],
    /// The share of the energy in 0-10 ms, 10-50 ms, 50-200 ms, 0.2-1 s and after.
    pub shape: [f32; 5],
    /// Side against middle, in dB: -60 is mono.
    pub width_db: f32,
    /// Octaves the brightness moves from the first 150 ms to what follows.
    pub sweep: f32,
}

fn mono(sound: &Sound) -> Vec<f32> {
    sound.data.chunks_exact(2).map(|f| 0.5 * (f[0] + f[1])).collect()
}

/// In place, a power of two long.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f64::consts::PI / len as f64;
        let (wr, wi) = (ang.cos() as f32, ang.sin() as f32);
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1f32, 0f32);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * cr - im[b] * ci, re[b] * ci + im[b] * cr);
                (re[b], im[b]) = (re[a] - tr, im[a] - ti);
                (re[a], im[a]) = (re[a] + tr, im[a] + ti);
                (cr, ci) = (cr * wr - ci * wi, cr * wi + ci * wr);
            }
        }
        len <<= 1;
    }
}

/// The power in each bin up to half the rate.
fn spectrum(x: &[f32]) -> Vec<f32> {
    let n = x.len().next_power_of_two().max(1024);
    let (mut re, mut im) = (vec![0f32; n], vec![0f32; n]);
    re[..x.len()].copy_from_slice(x);
    fft(&mut re, &mut im);
    (0..n / 2).map(|i| re[i] * re[i] + im[i] * im[i]).collect()
}

fn centroid(x: &[f32]) -> f32 {
    if x.len() < 64 {
        return 0.0;
    }
    let power = spectrum(x);
    let hz = RATE / (2.0 * power.len() as f32);
    let (mut sum, mut all) = (0f64, 0f64);
    for (i, p) in power.iter().enumerate().skip(1) {
        sum += *p as f64 * i as f64 * hz as f64;
        all += *p as f64;
    }
    if all > 0.0 { (sum / all) as f32 } else { 0.0 }
}

/// The two filters of BS.1770 at 48 kHz: the head's lift of the highs, and the ear's deafness to deep bass.
fn weighted(x: &[f32]) -> Vec<f32> {
    let stages: [([f64; 3], [f64; 2]); 2] = [([1.53512485958697, -2.69169618940638, 1.19839281085285], [-1.69065929318241, 0.73248077421585]), ([1.0, -2.0, 1.0], [-1.99004745483398, 0.99007225036621])];
    let mut y: Vec<f64> = x.iter().map(|v| *v as f64).collect();
    for (b, a) in stages {
        let (mut x1, mut x2, mut y1, mut y2) = (0f64, 0f64, 0f64, 0f64);
        for v in y.iter_mut() {
            let out = b[0] * *v + b[1] * x1 + b[2] * x2 - a[0] * y1 - a[1] * y2;
            (x2, x1, y2, y1) = (x1, *v, y1, out);
            *v = out;
        }
    }
    y.into_iter().map(|v| v as f32).collect()
}

/// The loudest stretch of `seconds`, as the mean power of both sides in dB.
fn loudest(sound: &Sound, seconds: f32) -> f32 {
    let left: Vec<f32> = sound.data.iter().step_by(2).copied().collect();
    let right: Vec<f32> = sound.data.iter().skip(1).step_by(2).copied().collect();
    let (l, r) = (weighted(&left), weighted(&right));
    let power: Vec<f64> = l.iter().zip(&r).map(|(a, b)| (*a as f64).powi(2) + (*b as f64).powi(2)).collect();
    let win = ((seconds * RATE) as usize).clamp(1, power.len().max(1));
    let mut sum: f64 = power[..win.min(power.len())].iter().sum();
    let mut best = sum;
    for i in win..power.len() {
        sum += power[i] - power[i - win];
        best = best.max(sum);
    }
    (10.0 * (best / win as f64).max(1e-12).log10()) as f32 - 0.691
}

/// The note, if the sound has one: the first strong peak of how well the sound fits itself moved by a lag.
fn pitch(x: &[f32]) -> Option<f32> {
    if x.len() < 2048 {
        return None;
    }
    let n = x.len().min(9600);
    let x = &x[..n];
    let energy: f32 = x.iter().map(|v| v * v).sum();
    if energy < 1e-8 {
        return None;
    }
    let (lo, hi) = ((RATE / 4000.0) as usize, ((RATE / 28.0) as usize).min(n / 2));
    let fit = |lag: usize| -> f32 {
        let (mut ab, mut aa, mut bb) = (0f32, 0f32, 0f32);
        for i in 0..n - lag {
            ab += x[i] * x[i + lag];
            aa += x[i] * x[i];
            bb += x[i + lag] * x[i + lag];
        }
        ab / (aa * bb).sqrt().max(1e-12)
    };
    let fits: Vec<f32> = (lo..hi).map(fit).collect();
    let best = fits.iter().cloned().fold(f32::MIN, f32::max);
    if best < 0.75 {
        return None;
    }
    // The shortest lag that fits nearly as well as the best one: the best itself is often a multiple of it.
    for i in 1..fits.len() - 1 {
        if fits[i] > 0.92 * best && fits[i] >= fits[i - 1] && fits[i] >= fits[i + 1] {
            let (a, b, c) = (fits[i - 1], fits[i], fits[i + 1]);
            let shift = if (a - 2.0 * b + c).abs() > 1e-9 { 0.5 * (a - c) / (a - 2.0 * b + c) } else { 0.0 };
            return Some(RATE / ((lo + i) as f32 + shift));
        }
    }
    None
}

/// `window`: the seconds over which loudness is taken.
pub fn look(sound: &Sound, window: f32) -> Look {
    let x = mono(sound);
    let peak = x.iter().fold(0f32, |m, v| m.max(v.abs())).max(1e-9);
    let stereo_peak = sound.data.iter().fold(0f32, |m, v| m.max(v.abs())).max(1e-9);
    let last = x.iter().rposition(|v| v.abs() > peak * 0.001).unwrap_or(0);
    let first = x.iter().position(|v| v.abs() > peak * 0.9).unwrap_or(0);
    let begin = x.iter().position(|v| v.abs() > peak * 0.001).unwrap_or(0);
    let body = &x[begin..=last.max(begin)];
    let power = spectrum(body);
    let hz = RATE / (2.0 * power.len() as f32);
    let all: f64 = power.iter().skip(1).map(|p| *p as f64).sum::<f64>().max(1e-20);
    let mut bands = [0f32; BANDS];
    for (b, band) in bands.iter_mut().enumerate() {
        let (lo, hi) = (22.0 * 2f32.powi(b as i32), 44.0 * 2f32.powi(b as i32));
        let sum: f64 = power.iter().enumerate().skip(1).filter(|(i, _)| (*i as f32 * hz) >= lo && (*i as f32 * hz) < hi).map(|(_, p)| *p as f64).sum();
        *band = (10.0 * (sum / all).max(1e-6).log10()) as f32;
    }
    let total: f64 = body.iter().map(|v| (*v as f64).powi(2)).sum::<f64>().max(1e-20);
    let cuts = [0.0, 0.01, 0.05, 0.2, 1.0, f32::MAX];
    let mut shape = [0f32; 5];
    for (k, s) in shape.iter_mut().enumerate() {
        let (a, b) = (((cuts[k] * RATE) as usize).min(body.len()), ((cuts[k + 1].min(1000.0) * RATE) as usize).min(body.len()));
        *s = (body[a..b].iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / total) as f32;
    }
    let (mut mid, mut side) = (0f64, 0f64);
    for f in sound.data.chunks_exact(2) {
        mid += ((f[0] + f[1]) as f64).powi(2);
        side += ((f[0] - f[1]) as f64).powi(2);
    }
    let early = &body[..body.len().min((0.15 * RATE) as usize)];
    let late = &body[body.len().min((0.15 * RATE) as usize)..];
    let (ce, cl) = (centroid(early), centroid(late));
    // The note is read after the stroke, where the sound has settled.
    let settled = &body[body.len().min((0.03 * RATE) as usize)..];
    Look {
        peak_db: 20.0 * stereo_peak.log10(),
        loud_db: loudest(sound, window),
        seconds: (last - begin) as f32 / RATE,
        attack_ms: (first.saturating_sub(begin)) as f32 * 1000.0 / RATE,
        pitch_hz: pitch(settled),
        centroid_hz: centroid(body),
        bands,
        shape,
        width_db: (10.0 * (side / mid.max(1e-20)).max(1e-6).log10()) as f32,
        sweep: if ce > 0.0 && cl > 0.0 { (ce / cl).log2() } else { 0.0 },
    }
}

/// How far two sounds are apart. Each part is scaled so that 1 is a difference anybody hears at once: 6 dB in the
/// octaves, half as long again, a quarter octave of brightness, a tone and a half of pitch.
pub fn distance(a: &Look, b: &Look) -> f32 {
    let spec = (a.bands.iter().zip(&b.bands).map(|(x, y)| ((x.max(-36.0) - y.max(-36.0)) / 6.0).powi(2)).sum::<f32>() / BANDS as f32).sqrt();
    let len = (a.seconds.max(0.005) / b.seconds.max(0.005)).log2().abs() / 0.58;
    let bright = (a.centroid_hz.max(20.0) / b.centroid_hz.max(20.0)).log2().abs() / 0.25;
    let note = match (a.pitch_hz, b.pitch_hz) {
        (Some(x), Some(y)) => 12.0 * (x / y).log2().abs() / 1.5,
        (None, None) => 0.0,
        _ => 1.5,
    };
    let shape = a.shape.iter().zip(&b.shape).map(|(x, y)| (x - y).abs()).sum::<f32>() / 0.3;
    let attack = ((a.attack_ms + 2.0) / (b.attack_ms + 2.0)).log2().abs();
    let width = (a.width_db.max(-30.0) - b.width_db.max(-30.0)).abs() / 9.0;
    let sweep = (a.sweep - b.sweep).abs() / 0.5;
    (spec * spec + len * len + bright * bright + note * note + shape * shape + attack * attack + width * width + sweep * sweep).sqrt()
}

pub fn is_drum(p: &Preset) -> bool {
    p.group.starts_with("drums")
}
/// The key a sound is judged on: a drum as it was made, a bass two octaves down.
pub fn home(p: &Preset) -> u8 {
    if p.group.starts_with("bass") { 36 } else { 60 }
}
/// How long the key is held, in ticks at 120 (960 to a beat).
pub fn held(p: &Preset) -> Ticks {
    if is_drum(p) || p.kind == "drum" {
        240
    } else if ["pads", "strings", "voices", "organs", "winds", "brass"].iter().any(|g| p.group.starts_with(g)) {
        3840
    } else {
        1920
    }
}

/// One note of a preset, as the browser lets it be heard, with the fader 12 dB down so that the master's guard has
/// nothing to do. The numbers of `look` are 12 dB under what a new channel gives.
pub fn play(p: &Preset) -> Sound {
    let strip = Strip { id: 0, name: String::new(), color: String::new(), volume_db: 0.0, pan: 0.0, width: 1.0, mute: false, solo: false, slots: Vec::new(), sends: Vec::new(), out: 0 };
    let len = 4 * 3840;
    let mut pattern = Pattern { id: 1, name: String::new(), color: String::new(), len, parts: Default::default() };
    pattern.parts.insert(1, vec![Note { t: 0, d: held(p), n: home(p), v: 0.8, p: 0.0, glide: false }]);
    let project = Project {
        format: 1, name: String::new(), by: String::new(), bpm: 120.0, beats_per_bar: 4, swing: 0.0, key: None,
        channels: vec![Channel {
            id: 1, name: String::new(), color: String::new(),
            instrument: Instrument { kind: p.kind.clone(), params: p.params.clone(), sample: None, preset: None, pack: p.pack.clone() },
            // A drum sounds as it was made on the key it is tried on, as in the browser.
            volume_db: -12.0, pan: 0.0, mute: false, solo: false, strip: 0, root: if p.kind == "drum" { home(p) } else { 60 }, choke: 0, hole: false,
        }],
        patterns: vec![pattern],
        playlist: Playlist { lanes: vec![Lane { name: String::new(), mute: false }], clips: vec![Clip { id: 1, lane: 0, at: 0, len, from: 0, mute: false, what: ClipWhat::Pattern { pattern: 1 } }] },
        automations: Vec::new(), mixer: vec![strip], markers: Vec::new(), samples: Vec::new(), game: GameInfo::default(), sung: Vec::new(),
    };
    render(&project, &Bank::new(), RATE, None, None, &mut |_| true)
}

/// A preset looked at: loudness over a tenth of a second for a drum, 0.4 s for everything held.
pub fn of(p: &Preset) -> Look {
    look(&play(p), if is_drum(p) || p.kind == "drum" { 0.1 } else { 0.4 })
}
