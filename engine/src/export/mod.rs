//! Writing sound out: wav, flac, stems and the file the games play.
mod flac;
mod game;
mod md5;
mod wav;

pub use game::game;
pub use wav::wav;

use crate::model::{Project, Ticks};
use crate::sound::{Bank, Sound};

/// How each sample is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bits {
    /// 16 bit whole numbers, with dither: noise of the size of the last bit, which turns rounding errors that
    /// would follow the music into an even hiss far below it.
    I16,
    I24,
    /// 32 bit floating point: exactly what the engine made.
    F32,
}

/// The song in the format without loss: every sample comes back as it was written. 16 bit (with dither) or 24;
/// `Bits::F32` is written as 24.
pub fn flac(sound: &Sound, bits: Bits, out: &mut dyn std::io::Write) -> std::io::Result<()> {
    let (whole, bps): (Vec<i32>, u32) = match bits {
        Bits::I16 => (wav::to_i16(&sound.data).map(i32::from).collect(), 16),
        _ => (wav::to_i24(&sound.data).collect(), 24),
    };
    flac::write(&whole, sound.channels as usize, sound.rate, bps, out)
}

/// Whole samples as they are, without rounding and without dither: for sound that already is 16 or 24 bit, like
/// a sample of the project, which must come back from its file exactly as it went in. `samples` are interleaved
/// and must fit into `bits` (8 to 24).
pub fn flac_exact(samples: &[i32], channels: u16, rate: u32, bits: u32, out: &mut dyn std::io::Write) -> std::io::Result<()> {
    let bits = bits.clamp(8, 24);
    let (low, high) = (-(1i32 << (bits - 1)), (1i32 << (bits - 1)) - 1);
    if samples.iter().any(|v| *v < low || *v > high) {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("a sample does not fit into {bits} bit")));
    }
    flac::write(samples, channels as usize, rate, bits, out)
}

/// One recording for each channel of the project that is not muted: its id, its name and its sound alone, through
/// its strip and the master. All are at least as long as the range.
pub fn stems(p: &Project, bank: &Bank, rate: f32, range: Option<(Ticks, Ticks)>, tell: &mut dyn FnMut(f32) -> bool) -> Vec<(u32, String, Sound)> {
    let wanted: Vec<_> = p.channels.iter().filter(|c| !c.mute).collect();
    let mut out = Vec::new();
    for (i, c) in wanted.iter().enumerate() {
        let (done, all) = (i as f32, wanted.len() as f32);
        let mut go_on = true;
        let sound = crate::render::render(p, bank, rate, range, Some(&[c.id]), &mut |x| {
            go_on = tell((done + x) / all);
            go_on
        });
        if !go_on {
            break;
        }
        out.push((c.id, c.name.clone(), sound));
    }
    out
}

/// A song as the games play it: `bytes` is the whole `.rtsong` file (see docs/from-the-games.md).
#[derive(Debug, Clone, PartialEq)]
pub struct GameSong {
    pub id: String,
    pub bytes: Vec<u8>,
    /// The header that also stands in the file, to show what was written.
    pub header: serde_json::Value,
}
