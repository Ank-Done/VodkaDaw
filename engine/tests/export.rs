//! The files that leave the program: they must hold exactly the sound, and other programs must be able to read them.
mod common;
use common::*;
use vodkadaw_engine::export::{flac, game, stems, wav, Bits};
use vodkadaw_engine::model::*;
use vodkadaw_engine::{render, Bank, Sound, AUDIO_CLIPS};

fn all(_: f32) -> bool {
    true
}
fn small() -> Project {
    let mut p = project();
    p.name = "Señal de prueba".into();
    p.by = "nobody".into();
    p.channels.push(channel(1, "drum", &[]));
    p.channels.push(channel(2, "drum", &[("model", 2.0)]));
    p.channels.push(sine(3));
    p.channels[1].pan = -0.5;
    p.channels[2].pan = 0.3;
    // Quiet enough that the master's guard has nothing to do: it would turn the sum down, but not the parts.
    p.channels.iter_mut().for_each(|c| c.volume_db = -10.0);
    song(&mut p, 1, 1920, &[note(0, 240, 60), note(960, 240, 60)]);
    song(&mut p, 2, 1920, &[note(480, 240, 60), note(1440, 240, 60), note(1680, 120, 62)]);
    song(&mut p, 3, 1920, &[note(0, 900, 45), note(960, 900, 52)]);
    p
}
fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

#[test]
fn wave_files_hold_the_sound_in_all_three_sizes() {
    let sound = render(&small(), &Bank::new(), RATE, None, None, &mut all);
    for (bits, bytes, format) in [(Bits::I16, 2usize, 1u16), (Bits::I24, 3, 1), (Bits::F32, 4, 3)] {
        let mut file = Vec::new();
        wav(&sound, bits, &mut file).expect("writing into memory");
        assert_eq!(&file[..4], b"RIFF");
        assert_eq!(u32_at(&file, 4) as usize, file.len() - 8);
        assert_eq!(&file[8..16], b"WAVEfmt ");
        assert_eq!(u16::from_le_bytes([file[20], file[21]]), format);
        assert_eq!(u16::from_le_bytes([file[22], file[23]]), 2);
        assert_eq!(u32_at(&file, 24), 48_000);
        assert_eq!(u16::from_le_bytes([file[34], file[35]]) as usize, bytes * 8);
        let data = file.windows(4).position(|w| w == b"data").expect("a data chunk") + 8;
        assert_eq!(u32_at(&file, data - 4) as usize, sound.data.len() * bytes);
        assert_eq!(file.len(), data + sound.data.len() * bytes);
        let worst = sound.data.iter().enumerate().fold(0f64, |m, (i, v)| {
            let at = data + i * bytes;
            let read = match bits {
                Bits::I16 => i16::from_le_bytes([file[at], file[at + 1]]) as f64 / 32767.0,
                Bits::I24 => (i32::from_le_bytes([0, file[at], file[at + 1], file[at + 2]]) >> 8) as f64 / 8_388_607.0,
                Bits::F32 => f32::from_le_bytes([file[at], file[at + 1], file[at + 2], file[at + 3]]) as f64,
            };
            m.max((read - *v as f64).abs())
        });
        // 16 bit is off by its rounding and its dither, at most a step and a half.
        let limit = match bits { Bits::I16 => 1.51 / 32767.0, Bits::I24 => 0.51 / 8_388_607.0, Bits::F32 => 0.0 };
        assert!(worst <= limit, "{bytes} bytes: off by {worst}");
    }
}

#[test]
fn dither_keeps_what_plain_rounding_would_lose() {
    // A tone a third of the smallest step high: rounding alone gives pure silence.
    let quiet: Vec<f32> = (0..96_000).flat_map(|i| [0.3 / 32767.0 * (std::f32::consts::TAU * 441.0 * i as f32 / RATE).sin(); 2]).collect();
    let mut file = Vec::new();
    wav(&Sound::new(48_000, 2, quiet.clone()), Bits::I16, &mut file).expect("writing into memory");
    let read: Vec<f32> = file[44..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32).collect();
    assert!(read.iter().any(|v| *v != 0.0), "the quiet tone was rounded away");
    // The tone is still in there, at its own level, under the noise.
    let alike: f32 = read.iter().zip(&quiet).map(|(a, b)| a * b * 32767.0).sum::<f32>() / quiet.iter().map(|b| (b * 32767.0).powi(2)).sum::<f32>();
    assert!((alike - 1.0).abs() < 0.15, "the tone came through at {alike} of its level");
    let mut again = Vec::new();
    wav(&Sound::new(48_000, 2, quiet), Bits::I16, &mut again).expect("writing into memory");
    assert!(file == again, "the same sound must give the same file");
}

#[test]
fn flac_gives_every_sample_back() {
    let sound = render(&small(), &Bank::new(), RATE, None, None, &mut all);
    for (bits, scale) in [(Bits::I24, 8_388_607.0f64), (Bits::I16, 32767.0)] {
        let mut file = Vec::new();
        flac(&sound, bits, &mut file).expect("writing into memory");
        let back = flac::read(&file).unwrap_or_else(|e| panic!("the FLAC cannot be read back: {e}"));
        assert_eq!((back.rate, back.channels, back.frames as usize), (48_000, 2, sound.frames()));
        assert_eq!(back.bps, if scale > 40_000.0 { 24 } else { 16 });
        let worst = back.samples.iter().zip(&sound.data).fold(0f64, |m, (a, b)| m.max((*a as f64 / scale - *b as f64).abs()));
        assert!(worst <= if scale > 40_000.0 { 0.51 } else { 1.51 } / scale, "off by {worst}");
        // It is smaller than the wave file, or it would be of no use.
        let mut plain = Vec::new();
        wav(&sound, bits, &mut plain).expect("writing into memory");
        assert!(file.len() < plain.len() * 7 / 10, "FLAC {} bytes, wave {}", file.len(), plain.len());
        // And the same samples as the wave file of the same size, dither and all.
        if scale < 40_000.0 {
            let wave: Vec<i32> = plain[44..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as i32).collect();
            assert!(wave == back.samples);
        }
    }
    // Sounds that test the corners: silence, one sample, noise that no guess can shrink, mono, and full scale.
    let mut rng = vodkadaw_engine::dsp::Rng::new(1);
    let noise: Vec<f32> = (0..10_000).map(|_| rng.bi()).collect();
    let square: Vec<f32> = (0..9000).map(|i| if i % 100 < 50 { 1.0 } else { -1.0 }).collect();
    for (name, channels, data) in [("silence", 2, vec![0.0; 9000]), ("one", 1, vec![0.5]), ("noise", 1, noise), ("square", 2, square), ("nothing", 2, Vec::new())] {
        for bits in [Bits::I16, Bits::I24] {
            let mut file = Vec::new();
            flac(&Sound::new(44_100, channels, data.clone()), bits, &mut file).expect("writing into memory");
            let back = flac::read(&file).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(back.samples.len(), data.len(), "{name}");
            if matches!(bits, Bits::I24) {
                let same = back.samples.iter().zip(&data).all(|(a, b)| *a == (*b as f64 * 8_388_607.0).round() as i32);
                assert!(same, "{name}: the samples differ");
            }
        }
    }
}

#[test]
fn whole_samples_pass_through_flac_untouched() {
    // A project's own samples are kept as FLAC: no dither, no rounding, every number as it was.
    let mut rng = vodkadaw_engine::dsp::Rng::new(5);
    let samples: Vec<i32> = (0..30_000).map(|i| (((i as f32 * 0.01).sin() * 20_000.0) as i32 + (rng.next_u32() % 7) as i32 - 3).clamp(-32_768, 32_767)).chain([-32_768, 32_767, 0, 1, -1, 5]).collect();
    for channels in [1u16, 2] {
        let mut file = Vec::new();
        vodkadaw_engine::export::flac_exact(&samples, channels, 44_100, 16, &mut file).expect("writing into memory");
        let back = flac::read(&file).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((back.bps, back.channels, back.rate), (16, channels as usize, 44_100));
        assert!(back.samples == samples, "the samples changed on their way through the file");
    }
    assert!(vodkadaw_engine::export::flac_exact(&[40_000], 1, 44_100, 16, &mut Vec::new()).is_err(), "a number too large for 16 bit is refused");
}

#[test]
fn stems_add_up_to_the_song() {
    let p = small();
    let mix = render(&p, &Bank::new(), RATE, None, None, &mut all);
    let parts = stems(&p, &Bank::new(), RATE, None, &mut all);
    assert_eq!(parts.iter().map(|(id, ..)| *id).collect::<Vec<_>>(), vec![1, 2, 3]);
    let mut sum = vec![0f32; mix.data.len()];
    for (_, name, sound) in &parts {
        assert!(!name.is_empty() && sound.peak() > 0.01);
        sum.iter_mut().zip(&sound.data).for_each(|(s, v)| *s += v);
    }
    let worst = sum.iter().zip(&mix.data).fold(0f32, |m, (a, b)| m.max((a - b).abs()));
    assert!(worst < 1e-4, "the stems together differ from the song by {worst}");
    // A stem of audio clips alone exists too, and is silent here.
    assert_eq!(render(&p, &Bank::new(), RATE, None, Some(&[AUDIO_CLIPS]), &mut all).peak(), 0.0);
}

#[test]
fn the_games_file_has_the_hole_and_the_missing_sounds() {
    // The player's line is a plain tone here: a tone is the same every time it is made, a snare's noise is not, and
    // this test puts the missing sounds back and compares.
    let mut p = small();
    p.channels[1] = sine(2);
    p.channels[1].volume_db = -10.0;
    p.channels[1].pan = -0.5;
    assert!(game(&p, &Bank::new(), &mut all).is_err(), "without a line for the player there is no game file");
    p.channels[1].hole = true;
    p.markers.push(Marker { at: 0, name: "Intro".into() });
    p.markers.push(Marker { at: 3840, name: "Drop".into() });
    p.game.preview_bar = 1;
    let song = game(&p, &Bank::new(), &mut all).unwrap_or_else(|e| panic!("{e}"));
    let b = &song.bytes;
    assert_eq!(&b[..8], b"RTSONG1\n");
    let head_len = u32_at(b, 8) as usize;
    let head: serde_json::Value = serde_json::from_slice(&b[12..12 + head_len]).expect("the header is JSON");
    assert_eq!(head, song.header);
    let n = |key: &str| head[key].as_u64().unwrap_or(u64::MAX) as usize;
    assert_eq!(b.len(), 12 + head_len + n("musicBytes") + n("soundBytes"));
    assert_eq!(n("rate"), 48_000);
    assert_eq!(head["id"], "se-al-de-prueba");

    // The recording: stereo, 16 bit, and it is the song without the player's line.
    let music = flac::read(&b[12 + head_len..][..n("musicBytes")]).unwrap_or_else(|e| panic!("the recording: {e}"));
    assert_eq!((music.rate, music.channels, music.bps, music.frames as usize), (48_000, 2, 16, n("frames")));
    let without = render(&p, &Bank::new(), 48_000.0, None, Some(&[1, 3, AUDIO_CLIPS]), &mut all);
    assert_eq!(music.frames as usize, without.frames());
    let worst = music.samples.iter().zip(&without.data).fold(0f32, |m, (a, b)| m.max((*a as f32 / 32767.0 - b).abs()));
    assert!(worst < 2.0 / 32767.0, "the recording is not the song with the hole: {worst}");

    // The missing sounds: mono, one after the other. The two snares that are alike share one; the third differs.
    let lengths: Vec<usize> = head["soundFrames"].as_array().expect("soundFrames").iter().map(|v| v.as_u64().unwrap_or(0) as usize).collect();
    assert_eq!(lengths.len(), 2);
    let sounds = flac::read(&b[12 + head_len + n("musicBytes")..]).unwrap_or_else(|e| panic!("the sounds: {e}"));
    assert_eq!((sounds.channels, sounds.bps, sounds.frames as usize), (1, 16, lengths.iter().sum::<usize>()));
    assert!(sounds.samples[..2000].iter().any(|v| v.abs() > 500), "the first missing sound starts at once");
    let cues = head["cues"].as_array().expect("cues");
    let events = head["song"]["events"].as_array().expect("events");
    assert_eq!((cues.len(), events.len()), (3, 3));
    assert_eq!(cues.iter().map(|c| c[0].as_u64().unwrap_or(9)).collect::<Vec<_>>(), vec![0, 0, 1]);
    assert!((-0.5..-0.3).contains(&cues[0][2].as_f64().unwrap_or(9.0)), "the cue carries the channel's place between the speakers");
    // 480 ticks at 120 are 250 ms.
    assert_eq!(events.iter().map(|e| e["t"].as_f64().unwrap_or(-1.0)).collect::<Vec<_>>(), vec![250.0, 750.0, 875.0]);
    assert_eq!(events[2]["note"], 62);
    assert_eq!(head["song"]["bpm"], 120.0);
    assert_eq!(head["song"]["previewMs"], 2000.0);
    assert_eq!(head["song"]["sections"][1]["fromBar"], 1);
    assert_eq!(head["song"]["title"], "Señal de prueba");

    // Put back in their places, the missing sounds make the whole song again.
    let whole = render(&p, &Bank::new(), 48_000.0, None, None, &mut all);
    let mut back: Vec<f32> = music.samples.iter().map(|v| *v as f32 / 32767.0).collect();
    back.resize(back.len().max(whole.data.len()) + 96_000, 0.0);
    let starts: Vec<usize> = lengths.iter().scan(0, |at, len| { let s = *at; *at += len; Some(s) }).collect();
    for (cue, event) in cues.iter().zip(events) {
        let (which, gain, pan) = (cue[0].as_u64().unwrap_or(0) as usize, cue[1].as_f64().unwrap_or(0.0) as f32, cue[2].as_f64().unwrap_or(0.0) as f32);
        let at = (event["t"].as_f64().unwrap_or(0.0) * 48.0).round() as usize;
        // The games' law, not ours: equal power (crates/sound/src/filter.rs there). With ours here this test could not
        // see that the line lay 3 dB too low in the games.
        let x = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        let (gl, gr) = (x.cos(), x.sin());
        for (i, v) in sounds.samples[starts[which]..starts[which] + lengths[which]].iter().enumerate() {
            let x = *v as f32 / 32767.0 * gain;
            if let Some(pair) = back.get_mut((at + i) * 2..(at + i) * 2 + 2) {
                pair[0] += x * gl;
                pair[1] += x * gr;
            }
        }
    }
    let worst = whole.data.iter().zip(&back).fold(0f32, |m, (a, b)| m.max((a - b).abs()));
    assert!(worst < 0.01, "song and recording plus missing sounds differ by {worst}");
}
