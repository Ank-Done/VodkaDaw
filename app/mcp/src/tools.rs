//! The tools as Claude sees them: few, at the level of a musician, each with a description that is enough to use
//! it without the manual. An order that changes the song is one step of undo.
use crate::Res;
use crate::doc::Desk;
use crate::edit::{self, text};
use crate::{listen, look, out, theory};
use serde_json::{Value, json};

pub struct Tools {
    desk: Desk,
}

fn tool(name: &str, title: &str, description: &str, properties: Value, required: &[&str], read_only: bool) -> Value {
    json!({
        "name": name,
        "title": title,
        "description": description,
        "inputSchema": { "type": "object", "properties": properties, "required": required },
        "annotations": { "title": title, "readOnlyHint": read_only, "openWorldHint": false },
    })
}

const NAME: &str = "A name as vodka_look shows it. A part of the name is enough when only one fits.";

impl Tools {
    pub fn new() -> Tools {
        Tools { desk: Desk::new() }
    }

    pub fn list(&self) -> Value {
        let s = |description: &str| json!({ "type": "string", "description": description });
        let n = |description: &str| json!({ "type": "number", "description": description });
        let b = |description: &str| json!({ "type": "boolean", "description": description });
        let part = json!({
            "channel": s(NAME),
            "steps": s("For drums: one sign for each step. x hit, X accent, o ghost note, - nothing. Spaces and | are ignored. \"x---x---x---x---\" is four on the floor."),
            "notes": s("For melody, bass and chords: tokens one after the other. C5:1/4 (C5 is middle C; lengths 1, 1/2, 1/4, 1/8, 1/16, 1/32, dotted 1/4., triplet 1/8t, beats 1.5b; a length stays until another is written), A4+C5+E5:1/2 (together), [Am7]:1 or [iv7]4:1/2 (a chord by name, or by degree of the song's key; the number is the octave of its root, 4 if left out), r:1/8 (rest), ~:1/4 (makes the note before longer), | (go on to the next bar line). After a note: ! short, @0.6 how hard (0 to 1). > in front glides from the note before."),
            "exact": { "type": "array", "description": "Exact notes when the text forms cannot say it: [{\"t\": 0, \"d\": 480, \"n\": \"C5\", \"v\": 0.8}], t and d in ticks from the pattern's start (960 a beat, 240 a sixteenth).", "items": { "type": "object" } },
            "grid": s("What one sign of \"steps\" is long: 1/16 (default), 1/32, 1/8, 1/8t or 1/16t (triplets, for rolls)."),
            "note": s("The pitch that \"steps\" play, like C3 for a tuned 808. Default: the channel's own."),
            "at_bar": n("The bar of the pattern at which the phrase starts. Default 1."),
            "repeat": n("Write the phrase this many times in a row."),
            "fill": b("Repeat the phrase to the end of the pattern."),
            "mode": s("\"replace\" (default): the channel's part in this pattern is written anew. \"add\": the notes join what is there."),
            "humanize": n("0 to 1: makes the hits differ in strength a little, off-beats softer. 0.5 is a good start for hats and shakers."),
            "clear": b("Empty this channel's part in the pattern."),
        });
        let mut write = part.as_object().cloned().unwrap_or_default();
        write.insert("pattern".into(), s("The pattern's name. A new name makes a new pattern. Name them by what they are: \"Drums A\", \"Bass verse\", \"Chords drop\"."));
        write.insert("bars".into(), n("How many bars the pattern is long. Left out: it grows to hold what is written."));
        write.insert("parts".into(), json!({ "type": "array", "description": "Several channels in one order: a list of objects with the same fields as above (channel, steps or notes, ...). Use it to write a whole drum pattern at once.", "items": { "type": "object", "properties": part } }));
        write.insert("rename".into(), s("A new name for the pattern."));
        write.insert("remove".into(), b("Remove the pattern and its clips."));
        json!([
            tool("vodka_session", "VodkaDaw: open, save, undo", "Choose the song to work on, save it, or take back the last order. Call this first. action \"live\": the song open in the VodkaDaw window (the person watches and can undo with Ctrl+Z). \"new\": a new song. \"open\": a .vodka project file. \"save\": write the project file. \"undo\": take back the last order. \"status\": where things stand. Without \"live\", new and open work on a file in the background; give \"live\": true to do them in the window instead.", json!({
                "action": { "type": "string", "enum": ["live", "new", "open", "save", "undo", "status"] },
                "path": s("For open and save: the full path of the .vodka file."),
                "overwrite": b("Only when the person wants a file that is already there replaced. Without it nothing that exists is written over, except what this session wrote itself."),
                "live": b("For new and open: do it in the open program, not in the background."),
                "name": s("For new: the song's title."),
                "bpm": n("For new: tempo, 40 to 300. Default 120."),
                "key": s("For new: like \"A minor\", \"F# dorian\"."),
                "swing": n("For new: 0 to 1."),
                "beats_per_bar": n("For new: 2 to 7. Default 4."),
            }), &["action"], false),
            tool("vodka_look", "VodkaDaw: look at the song", "See what is there, as short text. what \"song\": everything in brief (channels, patterns, the playlist bar by bar). \"pattern\": one pattern's notes, in the notation vodka_write takes. \"mixer\": strips, effects, sends, automation. \"playlist\": the arrangement. \"channel\": one instrument's knobs with their ranges. \"sounds\": the instruments, effects, drum kits and presets VodkaDaw has; with \"filter\" (kicks, bass, pads, dark, house, sax, reverb ...) the presets that fit, by group, name, mood or style, or an effect's parameters.", json!({
                "what": { "type": "string", "enum": ["song", "pattern", "mixer", "playlist", "channel", "sounds"] },
                "name": s("For pattern and channel: which one."),
                "filter": s("For sounds: words that all must fit, like \"bass dark\" or \"kit\" or \"comp\"."),
            }), &["what"], true),
            tool("vodka_song", "VodkaDaw: tempo, key, swing", "Set what holds for the whole song: tempo, key, swing, bar, title. The key lets chords be written by degree ([i], [VI]) and helps the person in the piano roll.", json!({
                "name": s("The title."), "bpm": n("40 to 300."), "key": s("Like \"A minor\"; \"none\" for no key. Scales: major, minor, harmonicMinor, dorian, phrygian, lydian, mixolydian, pentatonicMajor, pentatonicMinor, blues."),
                "swing": n("0 straight, 0.3 to 0.6 a shuffle, 1 triplets. Every second sixteenth comes later."), "beats_per_bar": n("2 to 7."), "preview_bar": n("The bar from which the games preview the song: the first bar of its best part."),
            }), &[], false),
            tool("vodka_instrument", "VodkaDaw: instruments", "Add, change or remove a channel: one instrument with its place in the mix. Add from a preset (find ids with vodka_look, what \"sounds\"), a whole drum kit at once (kit: house, techno, trap, dnb, breaks, lofi, latin, basico, acustico, rock, electro, afro, urbano, jazz), or a plain instrument by kind. Changing the preset keeps the notes. Route channels to named strips (\"Drums\", \"Bass\", \"Pads\") so they can be mixed as groups: a strip that does not exist is made.", json!({
                "action": { "type": "string", "enum": ["add", "change", "remove"], "description": "Default add." },
                "channel": s("For change and remove: which channel. For add: its name (or use \"name\")."),
                "name": s("The channel's name; for change: a new name."),
                "preset": s("A preset id like bass.sub, pad.calido, kit.house.kick, or its English name."),
                "kit": s("Add every drum of a kit as its own channel."),
                "kind": s("A plain instrument: drum, synth, fm, pluck, organ, choir."),
                "params": { "type": "object", "description": "The instrument's knobs by id, like {\"cutoff\": 900, \"filterType\": \"Low pass 24\", \"release\": 0.4}. See them with vodka_look, what \"channel\"." },
                "volume_db": n("-60 to 12. Leave headroom: -6 to -12 for most channels."), "pan": n("-1 left to 1 right."),
                "strip": s("The mixer strip it plays into, by name."), "root": s("The note a step plays, like C5."),
                "choke": n("Channels of one group (1 and up) cut each other off, like closed and open hat. 0: none."),
                "mute": b("Silence it."), "player_line": b("Make this the line a player plays in the games (needed for rtsong)."),
            }), &[], false),
            tool("vodka_write", "VodkaDaw: write notes", "Write notes into a pattern: drum steps, bass lines, melodies, chords. A pattern is a short piece (1 to 8 bars) for any number of channels; the playlist repeats and combines patterns into the song (vodka_arrange). Write short patterns and vary them (\"Drums A\", \"Drums B\", \"Fill\") instead of one long one. Notes are named as the piano roll names them: C5 is middle C; a bass lives around C3, chords around C4 to C5, leads C5 to C6.", Value::Object(write), &["pattern"], false),
            tool("vodka_theory", "VodkaDaw: scales and chords", "A reminder of the notes of a key and the chords on its degrees, or of the notes of one chord. Changes nothing.", json!({
                "key": s("Like \"A minor\". Left out: the song's key."), "chord": s("A chord to spell, like Am7, F#maj7, C/E, or a degree like iv7. As in vodka_write, [Am7] and [Am7]3 (with its octave) are read too."), "octave": n("The octave of the chord's root. Default 4."),
            }), &[], true),
            tool("vodka_arrange", "VodkaDaw: arrange the song", "Lay patterns out in time. \"sections\" lays the whole song out from bar 1 (replacing the pattern clips that were there) and names its parts: each section has a name, a length in bars and the patterns that play in it; a pattern shorter than the section repeats. \"Fill@8\" plays a pattern only from the section's bar 8, \"Drums A@1-7\" only in bars 1 to 7. A good song changes every 4 or 8 bars: things come in, drop out, and come back.", json!({
                "sections": { "type": "array", "description": "[{\"name\": \"Intro\", \"bars\": 8, \"patterns\": [\"Chords A\", \"Hats\"]}, {\"name\": \"Drop\", \"bars\": 16, \"patterns\": [\"Drums A@1-15\", \"Fill@16\", \"Bass A\", \"Chords A\"]}]", "items": { "type": "object" } },
                "place": { "type": "array", "description": "Single clips: [{\"pattern\": \"Fill\", \"bar\": 16, \"bars\": 1}].", "items": { "type": "object" } },
                "remove": { "type": "object", "description": "Take clips away: {\"from_bar\": 9, \"to_bar\": 16, \"pattern\": \"Bass A\"} (pattern optional)." },
                "markers": { "type": "array", "description": "Name places: [{\"bar\": 17, \"name\": \"Drop\"}].", "items": { "type": "object" } },
            }), &[], false),
            tool("vodka_mix", "VodkaDaw: mixer and effects", "Work on one mixer strip: its volume, pan, width, where it plays into, what it sends, and its effects. Effects: eq, filter, comp (compressor), duck (pumps down when another strip sounds: put it on bass or pads, listens: the kick's strip), reverb, delay, chorus, phaser, drive, gate, width, limiter. See an effect's parameters with vodka_look, what \"sounds\", filter: its kind. For reverb shared by many: add a strip \"Reverb\" with a reverb at mix 1 and send to it. Put a limiter last on \"Master\" (ceiling -1) for a finished song.", json!({
                "strip": s("Which strip, by name. \"Master\" is the end of the chain."),
                "add": b("Make a new strip of this name."), "remove": b("Remove the strip."),
                "volume_db": n("-60 to 12."), "pan": n("-1 to 1."), "width": n("0 mono, 1 as it is, 2 widest."), "mute": b("Silence it."), "name": s("A new name."),
                "out": s("The strip it plays into (default Master)."),
                "send": { "type": "object", "description": "{\"to\": \"Reverb\", \"db\": -12}. Without db: take the send away." },
                "effect": { "type": "object", "description": "{\"kind\": \"comp\", \"params\": {\"threshold\": -18, \"ratio\": 4}, \"mix\": 1, \"on\": true, \"listens\": \"Kick\"}. An effect of that kind on the strip is changed; if there is none it is added at the end. \"add\": true adds a second one. \"slot\": 2 names an effect by its place. \"remove\": true takes it away." },
            }), &["strip"], false),
            tool("vodka_automate", "VodkaDaw: automation", "Make a value move over time: a filter that opens through a build-up, a volume that fades in, a reverb that swells. Give the points; the value glides between them. One automation for each target: giving points again replaces it.", json!({
                "target": s("\"channel:<name>:<parameter>\" (an instrument's knob, volumeDb or pan), \"strip:<name>:<volumeDb|pan|width>\", or \"effect:<strip>:<effect kind or number>:<parameter or mix>\". Like \"channel:Bass:cutoff\" or \"effect:Pads:filter:cutoff\"."),
                "points": { "type": "array", "description": "[{\"bar\": 1, \"value\": 200}, {\"bar\": 9, \"value\": 6000}]: bar counts from 1 and may have a fraction (8.5); value is in the parameter's own unit (Hz, dB, 0 to 1). Optional \"bend\" -1 to 1 curves the way to the next point.", "items": { "type": "object" } },
                "until_bar": n("Hold the last value up to the end of this bar. Left out: to the bar line after the last point."),
                "remove": b("Stop this target from moving."),
            }), &["target"], false),
            tool("vodka_listen", "VodkaDaw: listen (measure the sound)", "Render the song (or some bars, or some channels alone) and measure it: loudness in LUFS, peaks and clipping, stereo width, the balance of sub, bass, mids and highs, how the hits sit on the grid, loudness section by section, and whether kick and bass mask each other. Each number comes with what it means and what to do. Use it after every round of changes: it is the only way to know what the song sounds like. Nothing plays through the speakers.", json!({
                "from_bar": n("Listen from this bar. Left out: the start."), "to_bar": n("Up to and with this bar. Left out: the end."),
                "only": { "description": "Channel names to hear alone, like [\"Kick\", \"Bass\"].", "type": "array", "items": { "type": "string" } },
                "picture": s("A full path ending in .png: writes a picture of the spectrum over time there, to look at."),
                "overwrite": b("Only when the person wants a file that is already there replaced. Without it nothing that exists is written over, except what this session wrote itself."),
            }), &[], true),
            tool("vodka_render", "VodkaDaw: write sound files", "Write the song as a sound file: wav16, wav24 (default), wav32, flac; \"stems\" writes one file for each channel into a folder; \"rtsong\" writes the file the games SpikeBeats and Arcana Tempo play (one channel must be the player's line).", json!({
                "path": s("The full path of the file (for stems: of the folder)."), "format": { "type": "string", "enum": ["wav16", "wav24", "wav32", "flac", "stems", "rtsong"] },
                "from_bar": n("From this bar."), "to_bar": n("Up to and with this bar."),
                "overwrite": b("Only when the person wants a file that is already there replaced. Without it nothing that exists is written over, except what this session wrote itself."),
            }), &["path"], false),
        ])
    }

    pub fn call(&mut self, name: &str, args: &Value) -> Res<String> {
        let desk = &mut self.desk;
        match name {
            "vodka_session" => {
                let live = args["live"].as_bool().unwrap_or(desk.is_live());
                match text(args, "action").unwrap_or("status") {
                    "live" => desk.attach(),
                    "new" => desk.fresh(edit::song::fresh(args)?, live),
                    "open" => desk.open(text(args, "path").ok_or("To open a project, give its \"path\": the full path of a .vodka file.")?, live),
                    "save" => desk.save(text(args, "path"), args["overwrite"] == true),
                    "undo" => desk.undo(),
                    "status" => desk.status(),
                    other => Err(format!("\"{other}\" is no action. Use live, new, open, save, undo or status.")),
                }
            }
            "vodka_look" => {
                if text(args, "what") == Some("sounds") {
                    return Ok(look::sounds(args));
                }
                let p = desk.project()?;
                match text(args, "what").unwrap_or("song") {
                    "song" => Ok(look::song(&p)),
                    "pattern" => look::pattern_grid(&p, &args["name"]),
                    "mixer" => Ok(look::mixer(&p)),
                    "playlist" => Ok(look::playlist(&p)),
                    "channel" => look::channel_sound(&p, &args["name"]),
                    other => Err(format!("\"{other}\" is nothing to look at. Use song, pattern, mixer, playlist, channel or sounds.")),
                }
            }
            "vodka_theory" => {
                let key = match text(args, "key") {
                    Some(name) => Some(theory::key(name)?),
                    None => desk.project().ok().and_then(|p| p.key),
                };
                match text(args, "chord") {
                    Some(written) => {
                        // As it is written in vodka_write, too: [Fm9] or [Fm9]3, the octave after the bracket.
                        let (name, own_octave) = match written.trim().strip_prefix('[').and_then(|rest| rest.split_once(']')) {
                            Some((name, "")) => (name, None),
                            Some((name, octave)) => (name, Some(octave.parse::<u8>().ok().filter(|o| *o <= 9).ok_or_else(|| format!("\"{written}\": after the bracket comes the octave of the root, 0 to 9, like [Am7]3."))?)),
                            None => (written.trim(), None),
                        };
                        let octave = match own_octave {
                            Some(octave) => octave,
                            None => edit::within(args, "octave", 0.0, 9.0)?.unwrap_or(4.0) as u8,
                        };
                        let notes = theory::chord(name, octave, key)?;
                        let names: Vec<String> = notes.iter().map(|n| theory::note_in(*n, key)).collect();
                        Ok(format!("{name}: {}. In vodka_write: [{name}]{octave}, or {}.", names.join(" "), names.join("+")))
                    }
                    None => key.map(theory::describe).ok_or_else(|| "Say which \"key\" (like \"A minor\"), or set the song's key with vodka_song.".to_string()),
                }
            }
            "vodka_song" => desk.change("song settings", &|p| edit::song::set(p, args)),
            "vodka_instrument" => desk.change("instrument", &|p| edit::instrument::order(p, args)),
            "vodka_write" => desk.change(&format!("write {}", text(args, "pattern").unwrap_or("notes")), &|p| edit::write::order(p, args)),
            "vodka_arrange" => desk.change("arrange", &|p| edit::arrange::order(p, args)),
            "vodka_mix" => desk.change(&format!("mix {}", text(args, "strip").unwrap_or_default()), &|p| edit::mix::order(p, args)),
            "vodka_automate" => desk.change("automation", &|p| edit::automate::order(p, args)),
            "vodka_listen" => listen::listen(desk, args),
            "vodka_render" => out::render_to(desk, args),
            other => Err(format!("There is no tool \"{other}\". The tools are: vodka_session, vodka_look, vodka_song, vodka_instrument, vodka_write, vodka_theory, vodka_arrange, vodka_mix, vodka_automate, vodka_listen, vodka_render.")),
        }
    }
}
