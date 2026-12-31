//! From a line of notes with words to the score the singing program reads. No file and no program here: only
//! the reckoning, so that it can be tried on its own.
use crate::say::{Said, say};
use serde::Deserialize;
use serde_json::{Value, json};

/// What the screens send to have a line sung. Ticks as in the project: 960 in a quarter note.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    #[serde(default)]
    pub name: String,
    pub bpm: f64,
    /// "es" (Spanish as it is sung in Latin America), "es-ES" (as in Spain), "en" or "ja".
    pub lang: String,
    /// The folder name of the voice. Empty: the first one.
    #[serde(default)]
    pub voice: String,
    pub notes: Vec<Sing>,
    #[serde(default)]
    pub breath: f32,
    #[serde(default)]
    pub power: f32,
    #[serde(default)]
    pub vibrato: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Sing {
    pub t: u32,
    pub d: u32,
    pub n: u8,
    #[serde(default)]
    pub w: String,
}

/// The singing program counts 480 ticks in a quarter note, and its score starts one bar in: the voice needs room
/// before the first note for a breath and for consonants, which are sung ahead of the beat.
pub const LEAD: u32 = 1920;
const MOST_NOTES: usize = 2000;
/// Ten minutes at the slowest tempo is far more than a line; beyond it somebody sent rubbish.
const LONGEST: u32 = 480 * 4 * 400;

/// How the program is told to say the words of each language.
pub fn phonemizer(lang: &str) -> &'static str {
    match lang {
        "en" => "OpenUtau.Core.DiffSinger.DiffSingerEnglishPhonemizer",
        "ja" => "OpenUtau.Core.DiffSinger.DiffSingerJapanesePhonemizer",
        _ => "OpenUtau.Core.DiffSinger.DiffSingerSpanishPhonemizer",
    }
}

/// Milliseconds of sound before the line's own start, at this tempo.
pub fn lead_ms(bpm: f64) -> f64 {
    f64::from(LEAD) / 480.0 * 60_000.0 / bpm
}

/// Spanish as most of the world sings it: "c" before e and i, and "z", sound like "s"; "ll" like "y". The program
/// reads the sounds off the spelling and reads it the way of Spain, so the word is respelt on its way there. The
/// person never sees this: their words stay as they wrote them.
fn latin(word: &str) -> String {
    let letters: Vec<char> = word.chars().collect();
    let mut out = String::with_capacity(word.len());
    let mut i = 0;
    while i < letters.len() {
        let (c, next) = (letters[i], letters.get(i + 1).copied());
        match c {
            // After an s, and after an x (which ends in one), it would be a second s: "escena", "excelente".
            'z' | 'c' if out.ends_with(['s', 'x']) && (c == 'z' || next.is_some_and(|n| "eiéí".contains(n))) => {}
            'z' => out.push('s'),
            'c' if next.is_some_and(|n| "eiéí".contains(n)) => out.push('s'),
            'l' if next == Some('l') => {
                out.push('y');
                i += 1;
            }
            _ => out.push(c),
        }
        i += 1;
    }
    out
}

/// The signs that hold the syllable before: the same as the screens take (views/singer/words.ts).
fn is_hold(word: &str) -> bool {
    matches!(word, "-" | "+" | "_" | "~" | "—" | "–" | "ー")
}

/// A syllable as the program may read it: small letters, digits and apostrophes. Its own signs ("+", brackets
/// with phonemes) come from us and never from what somebody typed.
fn clean(word: &str) -> String {
    word.chars().filter(|c| c.is_alphanumeric() || *c == '\'' || *c == '’').flat_map(char::to_lowercase).take(40).collect()
}

/// One voice: in time order, no note under 1 tick, none reaching into the next.
fn in_line(notes: &[Sing]) -> Vec<(u32, u32, u8, String)> {
    let mut sorted: Vec<&Sing> = notes.iter().filter(|n| n.d > 0).collect();
    sorted.sort_by_key(|n| n.t);
    let mut line: Vec<(u32, u32, u8, String)> = Vec::with_capacity(sorted.len());
    for note in sorted {
        let (t, end) = ((note.t + 1) / 2, (note.t.saturating_add(note.d) + 1) / 2);
        if let Some(last) = line.last_mut() {
            if t <= last.0 {
                continue;
            }
            last.1 = last.1.min(t - last.0);
        }
        if end > t {
            line.push((t, end - t, note.n.clamp(24, 107), note.w.trim().to_string()));
        }
    }
    line
}

/// The words as the program wants them: a whole word on its first note and "+" on each further syllable of it,
/// "+~" on a note that only holds the syllable before.
fn lyrics(line: &[(u32, u32, u8, String)], lang: &str) -> Vec<String> {
    let la = if lang == "ja" { "ら" } else { "la" };
    let mut out: Vec<String> = Vec::with_capacity(line.len());
    // The note that starts the word being written, while the syllable before ended in "-".
    let mut open: Option<usize> = None;
    let mut before = String::new();
    for (i, (t, _, _, word)) in line.iter().enumerate() {
        let joined = i > 0 && line[i - 1].0 + line[i - 1].1 == *t;
        if !joined {
            open = None;
        }
        if is_hold(word) {
            // After a silence there is nothing to hold: the syllable is sung again.
            out.push(if joined { "+~".to_string() } else if before.is_empty() { la.to_string() } else { before.clone() });
            continue;
        }
        let goes_on = word.ends_with('-') && lang != "ja";
        let text = clean(word);
        if text.is_empty() {
            open = None;
            before = la.to_string();
            out.push(la.to_string());
            continue;
        }
        before = text.clone();
        match open {
            Some(first) => {
                out[first].push_str(&text);
                out.push("+".to_string());
            }
            None => {
                out.push(text);
                open = goes_on.then_some(i);
            }
        }
        if !goes_on {
            open = None;
        }
    }
    // Whole words by now, so a letter and the one after it are never on two notes.
    if lang == "es" {
        for word in out.iter_mut().filter(|w| !w.starts_with('+')) {
            *word = latin(word);
        }
    }
    out
}

/// The score, and how many ticks of ours the line is long.
pub fn score(job: &Job, singer: &str) -> Said<(Value, u32)> {
    if !job.bpm.is_finite() || !(20.0..=400.0).contains(&job.bpm) {
        return Err(say("El tempo de la canción no sirve para cantar.", "The tempo of the song cannot be sung."));
    }
    let line = in_line(&job.notes);
    if line.is_empty() {
        return Err(say("No hay notas que cantar. Dibuja algunas o tómalas de un patrón.", "There are no notes to sing. Draw some or take them from a pattern."));
    }
    let end = line.last().map_or(0, |n| n.0 + n.1);
    if line.len() > MOST_NOTES || end > LONGEST {
        return Err(say("Esta línea es demasiado larga para cantarla de una vez. Pártela en varias.", "This line is too long to sing in one go. Split it into several."));
    }
    let words = lyrics(&line, &job.lang);
    // 0 leaves the voice's own vibrato; the program takes 0.5 to 1.6 times of it.
    let waver = f64::from(job.vibrato.clamp(-1.0, 1.0));
    let waver = if waver >= 0.0 { 1.0 + 0.6 * waver } else { 1.0 + 0.5 * waver };
    let mut notes = Vec::with_capacity(line.len() * 2);
    let mut at = 0;
    for ((t, d, n, _), lyric) in line.iter().zip(&words) {
        if *t > at {
            notes.push(json!({ "rest": t - at }));
        }
        // The program takes the vibrato on the note that starts a syllable; the notes that go on with it follow.
        let own = !lyric.starts_with('+') && (waver - 1.0).abs() > 0.01;
        notes.push(if own { json!({ "lyric": lyric, "tone": n, "duration": d, "vibrato": waver }) } else { json!([lyric, n, d]) });
        at = t + d;
    }
    let name: String = job.name.chars().filter(|c| !c.is_control()).take(60).collect();
    Ok((json!({ "name": name, "bpm": job.bpm, "time_signature": [4, 4], "start": LEAD, "singer": singer, "phonemizer": phonemizer(&job.lang), "notes": notes }), end * 2))
}

/// The curves that are the same over the whole line: air in the voice and how hard it pushes, -100 to 100.
pub fn curves(job: &Job) -> Vec<String> {
    [("brec", job.breath), ("tenc", job.power)].iter().filter_map(|(name, v)| {
        let value = (v.clamp(-1.0, 1.0) * 100.0).round() as i32;
        (value != 0).then(|| format!("{name}={value}"))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(lang: &str, notes: &[(u32, u32, u8, &str)]) -> Job {
        Job { name: "Línea".into(), bpm: 100.0, lang: lang.into(), voice: String::new(), notes: notes.iter().map(|(t, d, n, w)| Sing { t: *t, d: *d, n: *n, w: w.to_string() }).collect(), breath: 0.0, power: 0.0, vibrato: 0.0 }
    }

    #[test]
    fn words_reach_the_program_whole_with_a_sign_on_each_further_syllable() {
        crate::say::set_language("en");
        // "can-ta" over two notes, a held note, a silence of one beat, then "hoy" and a note without a word.
        let j = job("es", &[(0, 960, 60, "can-"), (960, 960, 62, "ta"), (1920, 960, 64, "-"), (3840, 960, 65, "¡Hoy!"), (4800, 960, 67, "")]);
        let (score, long) = score(&j, "C:/voz").expect("a score");
        assert_eq!(score["notes"], json!([["canta", 60, 480], ["+", 62, 480], ["+~", 64, 480], { "rest": 480 }, ["hoy", 65, 480], ["la", 67, 480]]));
        assert_eq!((long, &score["start"], &score["bpm"]), (5760, &json!(1920), &json!(100.0)));
        assert_eq!(score["phonemizer"], "OpenUtau.Core.DiffSinger.DiffSingerSpanishPhonemizer");
        assert_eq!(lead_ms(100.0), 2400.0);

        // A word cut by a silence ends there; a hold after a silence sings the syllable again.
        let j = job("en", &[(0, 480, 60, "to-"), (960, 480, 60, "night"), (1920, 480, 60, "-")]);
        assert_eq!(lyrics(&in_line(&j.notes), "en"), ["to", "night", "night"]);
        // Every sign the screens take for a hold is one here too, the short dash that a keyboard makes of "--" among them.
        let signs = ["-", "_", "+", "~", "—", "–", "ー"];
        let held: Vec<Sing> = std::iter::once("la").chain(signs).enumerate().map(|(i, w)| Sing { t: i as u32 * 480, d: 480, n: 60, w: w.to_string() }).collect();
        assert_eq!(lyrics(&in_line(&held), "es")[1..], vec!["+~"; signs.len()]);
        // "sc" and "xc" before e and i would come out as two s in a row: it is one.
        let j = job("es", &[(0, 480, 60, "es-"), (480, 480, 60, "ce-"), (960, 480, 60, "na"), (1440, 480, 60, "ex-"), (1920, 480, 60, "ce-"), (2400, 480, 60, "len-"), (2880, 480, 60, "te"), (3360, 480, 60, "piz-"), (3840, 480, 60, "za"), (4320, 480, 60, "ac-"), (4800, 480, 60, "ción")]);
        assert_eq!(lyrics(&in_line(&j.notes), "es"), ["esena", "+", "+", "exelente", "+", "+", "+", "pisa", "+", "acsión", "+"]);
        assert_eq!(lyrics(&in_line(&j.notes), "es-ES")[..4], ["escena", "+", "+", "excelente"]);
        // Latin America by default: "c" before e and i, "z" and "ll" are respelt for the program; Spain keeps them.
        let j = job("es", &[(0, 480, 60, "can-"), (480, 480, 60, "ción"), (960, 480, 60, "Luz"), (1440, 480, 60, "ca-"), (1920, 480, 60, "lle"), (2400, 480, 60, "co-"), (2880, 480, 60, "che")]);
        assert_eq!(lyrics(&in_line(&j.notes), "es"), ["cansión", "+", "lus", "caye", "+", "coche", "+"]);
        assert_eq!(lyrics(&in_line(&j.notes), "es-ES"), ["canción", "+", "luz", "calle", "+", "coche", "+"]);
        assert_eq!((phonemizer("es-ES"), phonemizer("es")), (phonemizer("es"), "OpenUtau.Core.DiffSinger.DiffSingerSpanishPhonemizer"));
        // Japanese: every sign is its own sound, and what we use as signs ourselves never gets through.
        let j = job("ja", &[(0, 480, 60, "そ"), (480, 480, 60, "ら"), (960, 480, 60, "ー"), (1440, 480, 60, "+[a b]")]);
        assert_eq!(lyrics(&in_line(&j.notes), "ja"), ["そ", "ら", "+~", "ab"]);
    }

    #[test]
    fn a_line_is_one_voice_and_its_controls_are_told_only_when_moved() {
        crate::say::set_language("en");
        // Out of order, two at once, one reaching into the next, one without length.
        let j = job("es", &[(960, 1920, 62, "b"), (0, 1440, 60, "a"), (960, 100, 70, "x"), (2000, 0, 60, "z")]);
        assert_eq!(in_line(&j.notes), [(0, 480, 60, "a".to_string()), (480, 960, 62, "b".to_string())]);
        assert!(score(&job("es", &[]), "v").is_err());
        assert!(score(&Job { bpm: f64::NAN, ..job("es", &[(0, 960, 60, "a")]) }, "v").is_err());
        assert!(score(&job("es", &[(0, 960, 60, "a"), (LONGEST * 2 + 10, 960, 60, "a")]), "v").is_err());

        let mut j = job("es", &[(0, 960, 60, "a")]);
        assert!(curves(&j).is_empty());
        (j.breath, j.power, j.vibrato) = (0.5, -2.0, 1.0);
        assert_eq!(curves(&j), ["brec=50", "tenc=-100"]);
        j.notes.push(Sing { t: 960, d: 960, n: 62, w: "-".into() });
        assert_eq!(score(&j, "v").expect("score").0["notes"], json!([{ "lyric": "a", "tone": 60, "duration": 480, "vibrato": 1.6 }, ["+~", 62, 480]]));
    }
}
