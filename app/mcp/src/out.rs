//! Writing the song out: one sound file, one for each channel, or the file the games play.
use crate::Res;
use crate::doc::Desk;
use crate::edit::{bar, bar_at, text};
use crate::listen::{RATE, loud};
use serde_json::Value;
use std::path::Path;
use vodkadaw_desk::files::target;
use vodkadaw_desk::files::project::with_ending;
use vodkadaw_desk::home::{file_name, write_whole};
use vodkadaw_engine::export::{Bits, flac, game, stems, wav};
use vodkadaw_engine::model::{Project, Ticks};
use vodkadaw_engine::{Sound, render};

/// "from_bar" and "to_bar" (both counted from 1, the last one included) as ticks, or the whole song.
pub fn range_of(p: &Project, args: &Value) -> Res<Option<(Ticks, Ticks)>> {
    let (from, to) = (bar_at(p, args, "from_bar")?, bar_at(p, args, "to_bar")?);
    if from.is_none() && to.is_none() {
        return Ok(None);
    }
    let end = crate::look::song_end(p);
    let (from, to) = (from.unwrap_or(0), to.map_or(end, |t| t + bar(p)));
    if to <= from {
        return Err("\"to_bar\" must not lie before \"from_bar\".".to_string());
    }
    Ok(Some((from, to)))
}

fn write(path: &Path, sound: &Sound, format: &str) -> Res<()> {
    let mut bytes = Vec::with_capacity(sound.data.len() * 3 + 128);
    match format {
        "wav16" => wav(sound, Bits::I16, &mut bytes),
        "wav32" => wav(sound, Bits::F32, &mut bytes),
        "flac" => flac(sound, Bits::I24, &mut bytes),
        _ => wav(sound, Bits::I24, &mut bytes),
    }
    .map_err(|e| format!("The sound could not be made into a file ({e})."))?;
    if write_whole(path, &bytes) { Ok(()) } else { Err(format!("The file {} could not be written. Choose a folder you may write to, and close programs that hold the file open.", path.display())) }
}

pub fn render_to(desk: &mut Desk, args: &Value) -> Res<String> {
    let path = text(args, "path").ok_or("Say where to write: \"path\", a full path like C:/Users/you/Music/song.wav (for stems: a folder).")?;
    let path = target::plain(path)?;
    let overwrite = args["overwrite"] == true;
    let format = text(args, "format").unwrap_or("wav24");
    // The file this will be, asked about before the work: a song is not rendered to learn that its place is taken.
    let file = match format {
        "stems" => None,
        "rtsong" => Some(with_ending(path.clone(), "rtsong")),
        "flac" => Some(with_ending(path.clone(), "flac")),
        "wav16" | "wav24" | "wav32" => Some(with_ending(path.clone(), "wav")),
        other => return Err(format!("\"{other}\" is no format. Use wav16, wav24, wav32, flac, stems (one file a channel, into a folder) or rtsong (for the games).")),
    };
    match &file {
        Some(file) => desk.may_write(file, overwrite)?,
        None if path.is_file() => return Err(format!("{} is a file. For stems, give a folder.", path.display())),
        None => {}
    }
    let (p, bank) = desk.sound()?;
    let range = range_of(&p, args)?;
    if crate::look::song_end(&p) == 0 {
        return Err("There is no song to write: the playlist is empty. Put patterns into it with vodka_arrange.".to_string());
    }
    if let Some(folder) = file.as_ref().and_then(|f| f.parent()) {
        std::fs::create_dir_all(folder).map_err(|e| format!("The folder {} could not be made ({e}).", folder.display()))?;
    }
    let file = file.unwrap_or_default();
    match format {
        "stems" => {
            let all = stems(&p, &bank, RATE, range, &mut |_| true);
            if all.is_empty() {
                return Err("No channel sounds, so there are no stems to write.".to_string());
            }
            let song = file_name(&p.name, "VodkaDaw");
            let files: Vec<_> = all.iter().enumerate().map(|(i, (_, name, _))| path.join(format!("{song} - {:02} {}.wav", i + 1, file_name(name, "channel")))).collect();
            // All or none: one stem that is in the way stops the lot before the first is written.
            for file in &files {
                desk.may_write(file, overwrite)?;
            }
            std::fs::create_dir_all(&path).map_err(|e| format!("The folder {} could not be made ({e}).", path.display()))?;
            let mut written = Vec::new();
            for (file, (_, _, sound)) in files.iter().zip(&all) {
                write(file, sound, "wav24")?;
                desk.wrote(file);
                written.push(format!("{} (peak {:.1} dBFS)", file.display(), loud::db(sound.peak())));
            }
            Ok(format!("Wrote {} stems, 24 bit WAV, each through its strip and the master:\n{}", written.len(), written.join("\n")))
        }
        "rtsong" => {
            let song = game(&p, &bank, &mut |_| true).map_err(|why| {
                if why.contains("no channel is marked") {
                    "The games need one channel as the line the player plays. Mark it: vodka_instrument, action \"change\", player_line: true. A clear, rhythmic line works best (a lead, a pluck, a drum).".to_string()
                } else {
                    format!("This song cannot be written for the games: {why}.")
                }
            })?;
            if !write_whole(&file, &song.bytes) {
                return Err(format!("The file {} could not be written.", file.display()));
            }
            desk.wrote(&file);
            Ok(format!("Wrote {} for the games SpikeBeats and Arcana Tempo ({} bytes). Its header: {}", file.display(), song.bytes.len(), song.header))
        }
        "wav16" | "wav24" | "wav32" | "flac" => {
            let sound = render(&p, &bank, RATE, range, None, &mut |_| true);
            write(&file, &sound, format)?;
            desk.wrote(&file);
            let loudness = loud::loudness(&sound);
            Ok(format!("Wrote {} ({format}, 48 kHz, {:.1} s): {:.1} LUFS, sample peak {:.1} dBFS. vodka_listen says more about how it sounds.", file.display(), sound.seconds(), loudness.integrated, loud::db(sound.peak())))
        }
        _ => Err("This format is not known.".to_string()),
    }
}
