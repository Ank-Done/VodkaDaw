//! Reads a sound file: WAV, MP3, FLAC, OGG, M4A. The file may come from a stranger, so it has a limit in size
//! and length, and a broken one gives a sentence and never a crash.
use crate::say::{Said, say, say_with};
use vodkadaw_engine::Sound;
use std::io::Cursor;
use std::path::Path;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;

/// The endings we read, lower case.
pub const KINDS: [&str; 5] = ["wav", "mp3", "flac", "ogg", "m4a"];
/// A sample is a hit, a loop or at most a whole song to cut up: 200 MB of file, fifteen minutes of sound.
pub const MAX_FILE_BYTES: u64 = 200 * 1024 * 1024;
pub const MAX_SECONDS: f64 = 15.0 * 60.0;

pub fn is_sound(path: &Path) -> bool {
    ending(path).is_some_and(|e| KINDS.contains(&e.as_str()))
}

pub fn ending(path: &Path) -> Option<String> {
    path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase)
}

fn unknown() -> String {
    say("Este archivo no es un sonido que podamos leer (WAV, MP3, FLAC, OGG, M4A).", "This is not a sound file we can read (WAV, MP3, FLAC, OGG, M4A).")
}

fn read(source: Box<dyn MediaSource>, ending: Option<&str>) -> Said<Sound> {
    let stream = MediaSourceStream::new(source, Default::default());
    let mut hint = Hint::new();
    if let Some(ending) = ending {
        hint.with_extension(ending);
    }
    let mut format = symphonia::default::get_probe().probe(&hint, stream, FormatOptions::default(), MetadataOptions::default()).map_err(|_| unknown())?;
    let track = format.default_track(TrackType::Audio).ok_or_else(unknown)?;
    let params = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or_else(unknown)?;
    let track_id = track.id;
    let mut decoder = symphonia::default::get_codecs().make_audio_decoder(params, &AudioDecoderOptions::default()).map_err(|_| unknown())?;
    let damaged = |e: SymphoniaError| say_with("El archivo de sonido está dañado.", "The sound file is damaged.", e);

    let (mut rate, mut channels) = (0u32, 0usize);
    let mut data: Vec<f32> = Vec::new();
    let mut block: Vec<f32> = Vec::new();
    let mut bad_in_a_row = 0;
    loop {
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            // A file that was cut off: what came before the cut is still a sound.
            Err(_) if !data.is_empty() => break,
            Err(e) => return Err(damaged(e)),
        };
        if packet.track_id != track_id {
            continue;
        }
        let audio = match decoder.decode(&packet) {
            Ok(audio) => audio,
            Err(SymphoniaError::DecodeError(_)) | Err(SymphoniaError::IoError(_)) => {
                // One bad frame is a click. A thousand are not a sound.
                bad_in_a_row += 1;
                if bad_in_a_row > 1000 {
                    break;
                }
                continue;
            }
            Err(_) if !data.is_empty() => break,
            Err(e) => return Err(damaged(e)),
        };
        bad_in_a_row = 0;
        let (r, c) = (audio.spec().rate(), audio.spec().channels().count());
        if !(4000..=768_000).contains(&r) || c == 0 || c > 32 {
            return Err(say_with("El archivo de sonido está dañado.", "The sound file is damaged.", format!("{c} × {r} Hz")));
        }
        if channels == 0 {
            (rate, channels) = (r, c);
        } else if (r, c) != (rate, channels) {
            // A stream that changes its shape half-way: keep the first part.
            break;
        }
        audio.copy_to_vec_interleaved(&mut block);
        // More than two channels: the first two are left and right in every format we read.
        if channels <= 2 {
            data.extend_from_slice(&block);
        } else {
            data.extend(block.chunks_exact(channels).flat_map(|f| [f[0], f[1]]));
        }
        if (data.len() / channels.min(2)) as f64 / rate as f64 > MAX_SECONDS {
            return Err(say("El sonido dura más de 15 minutos.", "The sound is longer than 15 minutes."));
        }
    }
    if data.is_empty() {
        return Err(say("El archivo no tiene sonido.", "The file has no sound in it."));
    }
    // A file may hold anything; the engine promises never to play a NaN.
    for v in &mut data {
        if !v.is_finite() {
            *v = 0.0;
        }
    }
    Ok(Sound::new(rate, channels.min(2) as u16, data))
}

/// Decodes a file that is in memory. `ending` ("mp3") helps to tell the formats apart.
pub fn decode_bytes(bytes: Vec<u8>, ending: Option<&str>) -> Said<Sound> {
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(say("El archivo de sonido pasa de 200 MB.", "The sound file is larger than 200 MB."));
    }
    let ending = ending.map(str::to_ascii_lowercase);
    // The decoders are written to return errors. Should one panic all the same on a file nobody has seen yet,
    // the person gets a sentence and the program goes on.
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| read(Box::new(Cursor::new(bytes)), ending.as_deref())))
        .unwrap_or_else(|_| Err(say("El archivo de sonido está dañado.", "The sound file is damaged.")))
}

/// Reads a sound file from the disk: its bytes as they came, and the sound in them.
pub fn read_file(path: &Path) -> Said<(Vec<u8>, Sound)> {
    let cannot = |e: std::io::Error| say_with("No se pudo leer el archivo.", "The file could not be read.", e);
    if std::fs::metadata(path).map_err(cannot)?.len() > MAX_FILE_BYTES {
        return Err(say("El archivo de sonido pasa de 200 MB.", "The sound file is larger than 200 MB."));
    }
    let bytes = std::fs::read(path).map_err(cannot)?;
    let sound = decode_bytes(bytes.clone(), ending(path).as_deref())?;
    Ok((bytes, sound))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use vodkadaw_engine::export::{Bits, wav};

    /// A second of a 440 Hz tone as a wave file, for the tests of this crate.
    pub fn tone_wav(rate: u32, channels: u16, seconds: f32) -> Vec<u8> {
        let frames = (rate as f32 * seconds) as usize;
        let data = (0..frames).flat_map(|i| std::iter::repeat_n((i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 0.5, channels as usize)).collect();
        let mut out = Vec::new();
        wav(&Sound::new(rate, channels, data), Bits::I16, &mut out).expect("a wave file in memory");
        out
    }

    #[test]
    fn a_wave_file_comes_back_as_the_sound_that_went_in() {
        let sound = decode_bytes(tone_wav(44_100, 2, 0.5), Some("wav")).expect("our own wave file");
        assert_eq!((sound.rate, sound.channels, sound.frames()), (44_100, 2, 22_050));
        assert!((sound.peak() - 0.5).abs() < 0.01, "peak {}", sound.peak());
    }

    #[test]
    fn rubbish_is_a_sentence_and_not_a_crash() {
        crate::say::set_language("en");
        assert!(decode_bytes(b"this is no sound at all".to_vec(), Some("mp3")).is_err());
        let mut cut = tone_wav(48_000, 1, 0.2);
        cut.truncate(20);
        assert!(decode_bytes(cut, Some("wav")).is_err());
        assert!(decode_bytes(Vec::new(), None).is_err());
    }
}
