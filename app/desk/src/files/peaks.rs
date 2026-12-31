//! The picture of a sound for the screens: for each slice of it the lowest and the highest value.
use vodkadaw_engine::Sound;

/// `buckets` pairs of lowest and highest, over the mix of all channels. A sound shorter than that has fewer.
pub fn peaks(sound: &Sound, buckets: usize) -> Vec<f32> {
    let frames = sound.frames();
    let buckets = buckets.clamp(1, 16_384).min(frames.max(1));
    let ch = sound.channels.max(1) as usize;
    let mut out = Vec::with_capacity(buckets * 2);
    for b in 0..buckets {
        let (from, to) = (b * frames / buckets, ((b + 1) * frames / buckets).max(b * frames / buckets + 1).min(frames));
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        for frame in sound.data[from * ch..to * ch].chunks_exact(ch) {
            let v = frame.iter().sum::<f32>() / ch as f32;
            (low, high) = (low.min(v), high.max(v));
        }
        if low > high {
            (low, high) = (0.0, 0.0);
        }
        out.extend([low, high]);
    }
    out
}

/// base64 of the numbers as little-endian f32, which is what `f32FromBase64` in the screens' bridge reads.
pub fn base64_f32(values: &[f32]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let n = (three[0] as u32) << 16 | (*three.get(1).unwrap_or(&0) as u32) << 8 | *three.get(2).unwrap_or(&0) as u32;
        out.push(ABC[(n >> 18) as usize & 63] as char);
        out.push(ABC[(n >> 12) as usize & 63] as char);
        out.push(if three.len() > 1 { ABC[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if three.len() > 2 { ABC[n as usize & 63] as char } else { '=' });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_shows_where_the_sound_is_loud() {
        // Silence, then a full swing, then silence.
        let mut data = vec![0.0; 300];
        data[100..200].iter_mut().enumerate().for_each(|(i, v)| *v = if i % 2 == 0 { 0.8 } else { -0.6 });
        let p = peaks(&Sound::new(48_000, 1, data), 3);
        assert_eq!(p, vec![0.0, 0.0, -0.6, 0.8, 0.0, 0.0]);
        assert_eq!(peaks(&Sound::new(48_000, 2, vec![0.5, -0.5]), 100), vec![0.0, 0.0], "left and right cancel in the mix; one frame gives one pair");
    }

    #[test]
    fn base64_is_the_one_everybody_reads() {
        assert_eq!(base64_f32(&[1.0]), "AACAPw==");
        assert_eq!(base64_f32(&[1.0, -2.0]), "AACAPwAAAMA=");
        assert_eq!(base64_f32(&[]), "");
    }
}
