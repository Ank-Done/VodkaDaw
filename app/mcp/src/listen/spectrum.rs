//! Where in the range of hearing the sound lies: its share in six bands, and a picture of it over time.
use vodkadaw_engine::Sound;

/// In place, for a length that is a power of two.
pub fn fft(re: &mut [f32], im: &mut [f32]) {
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
        let angle = -std::f64::consts::TAU / len as f64;
        let (wr, wi) = (angle.cos() as f32, angle.sin() as f32);
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1f32, 0f32);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let (xr, xi) = (re[b] * cr - im[b] * ci, re[b] * ci + im[b] * cr);
                re[b] = re[a] - xr;
                im[b] = im[a] - xi;
                re[a] += xr;
                im[a] += xi;
                (cr, ci) = (cr * wr - ci * wi, cr * wi + ci * wr);
            }
        }
        len <<= 1;
    }
}

pub const SIZE: usize = 4096;

/// The power in every bin of every window of the sound mixed to one channel: windows of 4096 samples, each
/// starting `hop` after the one before.
pub fn windows(sound: &Sound, hop: usize) -> Vec<Vec<f32>> {
    let mono = sound.mono();
    let hann: Vec<f32> = (0..SIZE).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / SIZE as f32).cos()).collect();
    let mut all = Vec::new();
    let mut at = 0;
    while at + SIZE <= mono.data.len() {
        let mut re: Vec<f32> = mono.data[at..at + SIZE].iter().zip(&hann).map(|(x, w)| x * w).collect();
        let mut im = vec![0f32; SIZE];
        fft(&mut re, &mut im);
        all.push((0..SIZE / 2).map(|i| re[i] * re[i] + im[i] * im[i]).collect());
        at += hop;
    }
    all
}

pub const BANDS: [(&str, f32, f32); 6] = [("sub", 20.0, 60.0), ("bass", 60.0, 250.0), ("low mid", 250.0, 500.0), ("mid", 500.0, 2000.0), ("high mid", 2000.0, 6000.0), ("air", 6000.0, 20000.0)];

/// The share of the whole power that lies in each band, in dB below the whole (0 would be everything).
pub fn balance(windows: &[Vec<f32>], rate: u32) -> [f64; 6] {
    let hz = rate as f32 / SIZE as f32;
    let mut sums = [0f64; 6];
    for window in windows {
        for (i, power) in window.iter().enumerate() {
            let f = i as f32 * hz;
            if let Some(band) = BANDS.iter().position(|(_, lo, hi)| f >= *lo && f < *hi) {
                sums[band] += *power as f64;
            }
        }
    }
    let all: f64 = sums.iter().sum();
    sums.map(|s| if s > 0.0 && all > 0.0 { 10.0 * (s / all).log10() } else { -120.0 })
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for b in bytes {
        crc ^= *b as u32;
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (!(crc & 1)).wrapping_add(1));
        }
    }
    !crc
}

/// A PNG of plain colours, 8 bits each of red, green and blue. Not compressed: a picture of a song is small, and
/// the program needs no library for it.
pub fn png(width: usize, height: usize, rgb: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((width * 3 + 1) * height);
    for row in rgb.chunks_exact(width * 3) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut z = vec![0x78, 0x01];
    let (mut a, mut b) = (1u32, 0u32);
    for byte in &raw {
        a = (a + *byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    let mut pieces = raw.chunks(65535).peekable();
    while let Some(piece) = pieces.next() {
        z.push(u8::from(pieces.peek().is_none()));
        z.extend_from_slice(&(piece.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(piece.len() as u16)).to_le_bytes());
        z.extend_from_slice(piece);
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut chunk = |kind: &[u8; 4], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc32(&body).to_be_bytes());
    };
    let mut head = Vec::new();
    head.extend_from_slice(&(width as u32).to_be_bytes());
    head.extend_from_slice(&(height as u32).to_be_bytes());
    head.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(b"IHDR", &head);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    out
}

/// From black over violet and orange to white, as the level goes from -80 dB to the loudest.
fn heat(share: f32) -> [u8; 3] {
    let stops: [(f32, [f32; 3]); 5] = [(0.0, [8.0, 8.0, 14.0]), (0.35, [70.0, 30.0, 120.0]), (0.6, [190.0, 60.0, 90.0]), (0.82, [250.0, 170.0, 60.0]), (1.0, [255.0, 255.0, 235.0])];
    let s = share.clamp(0.0, 1.0);
    let i = stops.iter().rposition(|(at, _)| *at <= s).unwrap_or(0).min(stops.len() - 2);
    let (a, b) = (stops[i], stops[i + 1]);
    let t = (s - a.0) / (b.0 - a.0);
    [0, 1, 2].map(|c| (a.1[c] + (b.1[c] - a.1[c]) * t) as u8)
}

/// The sound over time as a picture: time from left to right, 30 Hz at the bottom to 20 kHz at the top in equal
/// musical steps, brightness for level. A white tick at the bottom for every `tick_every` seconds (a bar).
pub fn picture(sound: &Sound, tick_every: f64) -> Vec<u8> {
    const HEIGHT: usize = 320;
    let width = ((sound.seconds() * 12.0) as usize).clamp(240, 1600);
    let hop = (sound.frames().saturating_sub(SIZE) / width).max(1);
    let all = windows(sound, hop);
    let hz = sound.rate as f32 / SIZE as f32;
    let top = all.iter().flat_map(|w| w.iter()).copied().fold(1e-12f32, f32::max);
    let mut rgb = vec![0u8; width * HEIGHT * 3];
    for x in 0..width {
        let Some(window) = all.get(x * all.len() / width) else { continue };
        for y in 0..HEIGHT {
            // Each row is a small band; its loudest bin stands for it, so thin lines stay visible.
            let edge = |row: usize| 30.0 * (20000.0f32 / 30.0).powf(row as f32 / HEIGHT as f32) / hz;
            let (from, to) = (edge(HEIGHT - 1 - y) as usize, (edge(HEIGHT - y) as usize).min(SIZE / 2 - 1));
            let power = window[from..=to.max(from)].iter().copied().fold(0f32, f32::max);
            let db = 10.0 * (power / top).max(1e-12).log10();
            let at = (y * width + x) * 3;
            rgb[at..at + 3].copy_from_slice(&heat((db + 80.0) / 80.0));
        }
    }
    if tick_every > 0.0 {
        let mut second = 0.0;
        while second < sound.seconds() {
            let x = ((second / sound.seconds()) * width as f64) as usize;
            for y in HEIGHT - 6..HEIGHT {
                let at = (y * width + x.min(width - 1)) * 3;
                rgb[at..at + 3].copy_from_slice(&[255, 255, 255]);
            }
            second += tick_every;
        }
    }
    png(width, HEIGHT, &rgb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tone_lies_in_its_band_and_the_picture_is_a_png() {
        let rate = 48_000u32;
        let data: Vec<f32> = (0..rate as usize * 2).map(|i| 0.5 * (std::f32::consts::TAU * 1000.0 * i as f32 / rate as f32).sin()).collect();
        let sound = Sound::new(rate, 1, data);
        let shares = balance(&windows(&sound, SIZE / 2), rate);
        assert!(shares[3] > -0.1, "all of a 1 kHz tone is in the mid band: {shares:?}");
        assert!(shares[0] < -60.0 && shares[5] < -60.0);
        let file = picture(&sound, 0.5);
        assert_eq!(&file[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        assert_eq!(crc32(b"IEND"), 0xAE42_6082, "the check sum every PNG ends with");
    }
}
