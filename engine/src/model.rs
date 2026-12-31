//! A project, as it stands in the file and as the screens hold it. Everything else is worked out from it.
//! Field names are the same in Rust, in the file and in the screens (`app/ui/src/model.ts`), in camelCase.
//! Every field that may be missing has a default, so files of older versions open.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Ticks in a quarter note. A step, which is a sixteenth, has 240.
pub const PPQ: u32 = 960;
pub const STEP: u32 = PPQ / 4;
pub type Ticks = u32;
/// Values by the id of the parameter. What is missing has the default of the catalog.
pub type Params = BTreeMap<String, f32>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    /// Always 1 today.
    pub format: u32,
    pub name: String,
    #[serde(default)]
    pub by: String,
    /// 40 to 300. One tempo for the whole project: the games need it that way.
    pub bpm: f64,
    /// Quarter notes in a bar, 2 to 7.
    pub beats_per_bar: u32,
    /// 0 to 1: how late every second step comes. 1 is a triplet feel.
    #[serde(default)]
    pub swing: f32,
    /// Only a help for the piano roll.
    #[serde(default)]
    pub key: Option<Key>,
    pub channels: Vec<Channel>,
    pub patterns: Vec<Pattern>,
    #[serde(default)]
    pub playlist: Playlist,
    #[serde(default)]
    pub automations: Vec<Automation>,
    /// The first strip is the master. It always exists and has id 0.
    pub mixer: Vec<Strip>,
    #[serde(default)]
    pub markers: Vec<Marker>,
    #[serde(default)]
    pub samples: Vec<Sample>,
    #[serde(default)]
    pub game: GameInfo,
    /// Lines for the singing voice (see `Sung`). The engine plays none of it: it plays the clip a line was sung into.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sung: Vec<Sung>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key {
    /// 0 is C, 11 is B.
    pub root: u8,
    pub scale: Scale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scale {
    Major,
    Minor,
    HarmonicMinor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    PentatonicMajor,
    PentatonicMinor,
    Blues,
}

/// One instrument with its place in the mixer. In the step view it is a row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Channel {
    pub id: u32,
    pub name: String,
    /// "#rrggbb"
    pub color: String,
    pub instrument: Instrument,
    #[serde(default)]
    pub volume_db: f32,
    /// -1 left, 1 right.
    #[serde(default)]
    pub pan: f32,
    #[serde(default)]
    pub mute: bool,
    #[serde(default)]
    pub solo: bool,
    /// The id of the mixer strip it plays into. 0 is the master itself.
    #[serde(default)]
    pub strip: u32,
    /// The note that a step plays, 60 is C5 in this program as in others that count from 0.
    #[serde(default = "middle")]
    pub root: u8,
    /// Channels of one group (not 0) cut each other off: a closed hat ends the open one.
    #[serde(default)]
    pub choke: u32,
    /// The line that is left out of the recording for the games. There the player's hits play it.
    #[serde(default)]
    pub hole: bool,
}
fn middle() -> u8 {
    60
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Instrument {
    /// The id of an instrument of the catalog: "drum", "synth", "fm", "pluck", "sampler", ...
    pub kind: String,
    #[serde(default)]
    pub params: Params,
    /// The sampler's sound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample: Option<u32>,
    /// Which preset it started from, for the display.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    /// The pack of recordings `multi` plays, by its id. A project file without it reads as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pack: Option<String>,
}

/// A piece of music for any number of channels. It is as long as `len`, whatever stands in it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pattern {
    pub id: u32,
    pub name: String,
    pub color: String,
    pub len: Ticks,
    /// Notes by the id of the channel, sorted by t.
    #[serde(default)]
    pub parts: BTreeMap<u32, Vec<Note>>,
}

/// Steps and piano roll show the same notes: a step is a note of one step's length on the channel's root.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub t: Ticks,
    pub d: Ticks,
    /// MIDI number, 0 to 127.
    pub n: u8,
    /// Velocity, 0 to 1.
    pub v: f32,
    /// Pan, -1 to 1.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub p: f32,
    /// Glides from the note before it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub glide: bool,
}
fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

/// The arrangement: clips on lanes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Playlist {
    pub lanes: Vec<Lane>,
    pub clips: Vec<Clip>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lane {
    pub name: String,
    #[serde(default)]
    pub mute: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Clip {
    pub id: u32,
    /// Index into `lanes`.
    pub lane: u32,
    pub at: Ticks,
    pub len: Ticks,
    /// Where in its content the clip starts. A pattern that is shorter than its clip repeats.
    #[serde(default)]
    pub from: Ticks,
    #[serde(default)]
    pub mute: bool,
    pub what: ClipWhat,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ClipWhat {
    Pattern { pattern: u32 },
    /// Sound from a file. It does not repeat. Without `fit` it is as long as the file is, whatever the tempo.
    Audio {
        sample: u32,
        gain_db: f32,
        strip: u32,
        fade_in: Ticks,
        fade_out: Ticks,
        /// The whole sound, once through, is this many ticks long, and its pitch stays: it follows the tempo.
        /// `from` and `len` of the clip are then measured in the fitted sound. Left out: the file's own length.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fit: Option<Ticks>,
        /// The pitch in semitones, -24 to 24, without changing the length.
        #[serde(default, skip_serializing_if = "is_zero")]
        semitones: f32,
        /// The sung notes of the recording that were moved by hand. The recording itself is never changed: these
        /// are worked into the sound when the project is played or exported. Left out when there are none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tune: Vec<TuneNote>,
    },
    Automation { automation: u32 },
}

/// One sung note of a recording and what was done to it by hand. A note whose place, length and tone are as
/// they were sung plays sample for sample as it was recorded.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TuneNote {
    /// Where it lies in the recording: its first frame and the frame after its last, at the recording's rate.
    pub s: u32,
    pub e: u32,
    /// Where it starts now and how long it is now, in the same frames.
    pub at: u32,
    pub len: u32,
    /// The tone it was sung at and the tone it is to have, as MIDI numbers with a fraction.
    pub was: f32,
    pub pitch: f32,
    /// How much of its own movement around that tone it keeps: 1 all of the vibrato, 0 a straight line.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub keep: f32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub gain_db: f32,
}
fn is_one(v: &f32) -> bool {
    *v == 1.0
}

/// A value that moves. It acts where a clip of it lies in the playlist.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Automation {
    pub id: u32,
    pub name: String,
    pub target: Target,
    /// Sorted by t, counted from the start of the clip.
    pub points: Vec<Point>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub t: Ticks,
    /// 0 to 1 across the range of the parameter, along its curve.
    pub v: f32,
    /// -1 to 1: how the way to the next point is bent.
    #[serde(default)]
    pub bend: f32,
}

/// Something that can be turned while the music plays: by hand or by an automation.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "of", rename_all = "camelCase")]
pub enum Target {
    /// "volumeDb", "pan" or a parameter of its instrument.
    Channel { id: u32, param: String },
    /// "volumeDb", "pan" or "width".
    Strip { id: u32, param: String },
    /// "mix" or a parameter of the effect in that place.
    Slot { strip: u32, slot: usize, param: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Strip {
    pub id: u32,
    pub name: String,
    pub color: String,
    #[serde(default)]
    pub volume_db: f32,
    #[serde(default)]
    pub pan: f32,
    /// 0 is mono, 1 as it is, 2 as wide as it goes.
    #[serde(default = "one")]
    pub width: f32,
    #[serde(default)]
    pub mute: bool,
    #[serde(default)]
    pub solo: bool,
    #[serde(default)]
    pub slots: Vec<Slot>,
    #[serde(default)]
    pub sends: Vec<Send>,
    /// The strip it plays into. The master's own value means nothing.
    #[serde(default)]
    pub out: u32,
}
fn one() -> f32 {
    1.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Slot {
    /// The id of an effect of the catalog: "eq", "comp", "reverb", ...
    pub kind: String,
    #[serde(default)]
    pub params: Params,
    #[serde(default = "yes")]
    pub on: bool,
    #[serde(default = "one")]
    pub mix: f32,
    /// The strip that a compressor or a ducker listens to instead of its own sound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listens: Option<u32>,
}
fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Send {
    pub to: u32,
    pub db: f32,
}

/// A name in the timeline: Intro, Drop. The games take them as the parts of the song.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    pub at: Ticks,
    pub name: String,
}

/// A sound file. The samples themselves lie beside the project in its file (docs/plan.md, "The file").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sample {
    pub id: u32,
    pub name: String,
    /// Path inside the project's file, like "samples/3.flac".
    pub file: String,
    pub rate: u32,
    pub channels: u32,
    pub frames: u64,
}

/// What the games want to know about the song.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameInfo {
    /// The bar from which the map list plays the song.
    #[serde(default)]
    pub preview_bar: u32,
}

/// A line to be sung: notes with words on them. A singing program outside (docs/singer.md) turns it into a sound,
/// which lies in the song as an ordinary audio clip. Kept here so that the words can be changed and sung again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sung {
    pub id: u32,
    #[serde(default)]
    pub name: String,
    /// How the words are said: "es" (Spanish as sung in Latin America), "es-ES" (as in Spain), "en" or "ja".
    #[serde(default = "spanish")]
    pub lang: String,
    /// The name of the voice's folder in the singing program. Empty: the first one found.
    #[serde(default)]
    pub voice: String,
    /// Where in the song the line starts.
    #[serde(default)]
    pub at: Ticks,
    /// The words as they were typed, before they were spread over the notes.
    #[serde(default)]
    pub words: String,
    /// One voice: sorted by t, never two at once.
    #[serde(default)]
    pub notes: Vec<SungNote>,
    /// -1 to 1 each; 0 is the voice as it is. Air in the voice, how hard it pushes, how much it wavers on long notes.
    #[serde(default)]
    pub breath: f32,
    #[serde(default)]
    pub power: f32,
    #[serde(default)]
    pub vibrato: f32,
    /// The clip of the playlist this line was last sung into. It counts only while it plays `sample`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<u32>,
    /// The sound of the last take, among the project's samples. Every clip that plays it is this line's voice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample: Option<u32>,
    /// The tempo of the song when that was done. The clip is a recording: at another tempo it no longer fits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sung_bpm: Option<f64>,
    /// Where the line started then: the clip that still lies as it was put is told by it from one that was arranged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sung_at: Option<Ticks>,
}
fn spanish() -> String {
    "es".to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SungNote {
    pub t: Ticks,
    pub d: Ticks,
    /// MIDI number.
    pub n: u8,
    /// The syllable. It ends in "-" when its word goes on with the next note; "-" alone holds the syllable before
    /// it; empty is sung as "la".
    #[serde(default)]
    pub w: String,
}
