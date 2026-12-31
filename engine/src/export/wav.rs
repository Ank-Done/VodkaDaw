//! The plain wave file.
use super::Bits;
use crate::dsp::Rng;
use crate::sound::Sound;
use std::io::{Result, Write};

/// Rounds to 16 bit with dither. Two random numbers make noise shaped like a triangle, which is the least noise
/// that frees the rounding error from the music completely. The same sound gives the same file every time.
pub(super) fn to_i16(data: &[f32]) -> impl Iterator<Item = i16> + '_ {
    let mut rng = Rng::new(0x5eed_d17e);
    data.iter().map(move |&x| {
        let noise = rng.uni() - rng.uni();
        (x * 32767.0 + noise).round().clamp(-32768.0, 32767.0) as i16
    })
}

pub(super) fn to_i24(data: &[f32]) -> impl Iterator<Item = i32> + '_ {
    data.iter().map(|&x| (x as f64 * 8_388_607.0).round().clamp(-8_388_608.0, 8_388_607.0) as i32)
}

pub fn wav(sound: &Sound, bits: Bits, out: &mut dyn Write) -> Result<()> {
    let (bytes, format): (u32, u16) = match bits {
        Bits::I16 => (2, 1),
        Bits::I24 => (3, 1),
        Bits::F32 => (4, 3),
    };
    let channels = sound.channels.max(1) as u32;
    let size = sound.data.len() as u64 * bytes as u64;
    if size > u32::MAX as u64 - 64 {
        return Err(std::io::Error::other("too long for a wave file"));
    }
    let size = size as u32;
    // Floating point needs one more chunk, "fact", that says how many frames there are.
    let fact = if format == 3 { 12 } else { 0 };
    out.write_all(b"RIFF")?;
    out.write_all(&(4 + 24 + fact + 8 + size + (size & 1)).to_le_bytes())?;
    out.write_all(b"WAVEfmt ")?;
    out.write_all(&16u32.to_le_bytes())?;
    out.write_all(&format.to_le_bytes())?;
    out.write_all(&(channels as u16).to_le_bytes())?;
    out.write_all(&sound.rate.to_le_bytes())?;
    out.write_all(&(sound.rate * channels * bytes).to_le_bytes())?;
    out.write_all(&((channels * bytes) as u16).to_le_bytes())?;
    out.write_all(&((bytes * 8) as u16).to_le_bytes())?;
    if format == 3 {
        out.write_all(b"fact")?;
        out.write_all(&4u32.to_le_bytes())?;
        out.write_all(&(sound.frames() as u32).to_le_bytes())?;
    }
    out.write_all(b"data")?;
    out.write_all(&size.to_le_bytes())?;
    let mut buf = Vec::with_capacity(size as usize + 1);
    match bits {
        Bits::I16 => to_i16(&sound.data).for_each(|v| buf.extend_from_slice(&v.to_le_bytes())),
        Bits::I24 => to_i24(&sound.data).for_each(|v| buf.extend_from_slice(&v.to_le_bytes()[..3])),
        Bits::F32 => sound.data.iter().for_each(|v| buf.extend_from_slice(&v.to_le_bytes())),
    }
    if size & 1 == 1 {
        buf.push(0);
    }
    out.write_all(&buf)
}
