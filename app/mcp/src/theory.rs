//! Names of notes, scales and chords, as a musician writes them. Octaves count as the program's piano roll shows
//! them: C5 is MIDI 60 (middle C), so what Claude writes is what the person reads on the keys.
use crate::Res;
use vodkadaw_engine::model::{Key, Scale};

const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

const FLAT_NAMES: [&str; 12] = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];

/// Whether a musician writes this key with flats: its notes are those of F, Bb, Eb, Ab or Db major.
fn flat(key: Key) -> bool {
    // How far the scale's root lies above the root of the major scale with the same notes.
    let above = match key.scale {
        Scale::Major | Scale::PentatonicMajor => 0,
        Scale::Dorian => 2,
        Scale::Phrygian => 4,
        Scale::Lydian => 5,
        Scale::Mixolydian => 7,
        Scale::Minor | Scale::HarmonicMinor | Scale::PentatonicMinor | Scale::Blues => 9,
    };
    matches!((key.root + 12 - above) % 12, 5 | 10 | 3 | 8 | 1)
}

/// The names of the twelve notes as this key spells them: Ab and Eb in F minor, G# and D# in E major.
pub fn names_in(key: Option<Key>) -> &'static [&'static str; 12] {
    if key.is_some_and(flat) { &FLAT_NAMES } else { &NAMES }
}

/// A note by name and octave, spelled as the key spells it.
pub fn note_in(n: u8, key: Option<Key>) -> String {
    format!("{}{}", names_in(key)[n as usize % 12], n / 12)
}

/// "C", "F#", "Bb" to 0..11, and what is left of the text.
pub fn pitch_class(text: &str) -> Option<(u8, &str)> {
    let mut chars = text.chars();
    let base = match chars.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    Some(match rest.chars().next() {
        Some('#') => ((base + 1) % 12, &rest[1..]),
        Some('b') => ((base + 11) % 12, &rest[1..]),
        _ => (base, rest),
    })
}

/// "C5", "f#3", "Bb4" or a MIDI number.
pub fn note(text: &str) -> Res<u8> {
    let wrong = || format!("\"{text}\" is not a note. Write a name with its octave, like C5 (middle C, MIDI 60), F#3 or Bb4, or a MIDI number 0 to 127.");
    if let Ok(n) = text.parse::<u8>() {
        return if n <= 127 { Ok(n) } else { Err(wrong()) };
    }
    let (pc, rest) = pitch_class(text).ok_or_else(wrong)?;
    let octave: u8 = rest.parse().map_err(|_| wrong())?;
    let n = octave as u32 * 12 + pc as u32;
    if n <= 127 { Ok(n as u8) } else { Err(wrong()) }
}

pub const SCALES: [(&str, Scale, &[u8]); 10] = [
    ("major", Scale::Major, &[0, 2, 4, 5, 7, 9, 11]),
    ("minor", Scale::Minor, &[0, 2, 3, 5, 7, 8, 10]),
    ("harmonicMinor", Scale::HarmonicMinor, &[0, 2, 3, 5, 7, 8, 11]),
    ("dorian", Scale::Dorian, &[0, 2, 3, 5, 7, 9, 10]),
    ("phrygian", Scale::Phrygian, &[0, 1, 3, 5, 7, 8, 10]),
    ("lydian", Scale::Lydian, &[0, 2, 4, 6, 7, 9, 11]),
    ("mixolydian", Scale::Mixolydian, &[0, 2, 4, 5, 7, 9, 10]),
    ("pentatonicMajor", Scale::PentatonicMajor, &[0, 2, 4, 7, 9]),
    ("pentatonicMinor", Scale::PentatonicMinor, &[0, 3, 5, 7, 10]),
    ("blues", Scale::Blues, &[0, 3, 5, 6, 7, 10]),
];

pub fn scale_name(scale: Scale) -> &'static str {
    SCALES.iter().find(|s| s.1 == scale).map_or("major", |s| s.0)
}
pub fn steps_of(scale: Scale) -> &'static [u8] {
    SCALES.iter().find(|s| s.1 == scale).map_or(&[0, 2, 4, 5, 7, 9, 11], |s| s.2)
}

/// "A minor", "F# dorian", "Eb harmonicMinor"; "Am" and "C" are understood too.
pub fn key(text: &str) -> Res<Key> {
    let wrong = || format!("\"{text}\" is not a key. Write a root and a scale, like \"A minor\" or \"F# dorian\". Scales: {}.", SCALES.map(|s| s.0).join(", "));
    let text = text.trim();
    let (root, rest) = pitch_class(text).ok_or_else(wrong)?;
    let word = rest.trim().replace([' ', '-', '_'], "").to_lowercase();
    let scale = match word.as_str() {
        "" | "maj" => Scale::Major,
        "m" | "min" => Scale::Minor,
        _ => SCALES.iter().find(|s| s.0.to_lowercase() == word).map(|s| s.1).ok_or_else(wrong)?,
    };
    Ok(Key { root, scale })
}

pub fn key_name(key: Key) -> String {
    format!("{} {}", names_in(Some(key))[key.root as usize % 12], scale_name(key.scale))
}

/// The intervals of a chord quality above its root: "", "m", "7", "maj7", "m7", "dim", "sus4", "m9" ...
fn quality(text: &str) -> Option<Vec<u8>> {
    Some(match text {
        "" | "maj" | "M" => vec![0, 4, 7],
        "m" | "min" | "-" => vec![0, 3, 7],
        "5" => vec![0, 7],
        "dim" | "o" => vec![0, 3, 6],
        "aug" | "+" => vec![0, 4, 8],
        "sus2" => vec![0, 2, 7],
        "sus4" | "sus" => vec![0, 5, 7],
        "6" => vec![0, 4, 7, 9],
        "m6" => vec![0, 3, 7, 9],
        "7" => vec![0, 4, 7, 10],
        "maj7" | "M7" => vec![0, 4, 7, 11],
        "m7" | "min7" => vec![0, 3, 7, 10],
        "mmaj7" | "mM7" => vec![0, 3, 7, 11],
        "dim7" | "o7" => vec![0, 3, 6, 9],
        "m7b5" => vec![0, 3, 6, 10],
        "7sus4" => vec![0, 5, 7, 10],
        "9" => vec![0, 4, 7, 10, 14],
        "maj9" | "M9" => vec![0, 4, 7, 11, 14],
        "m9" | "min9" => vec![0, 3, 7, 10, 14],
        "add9" => vec![0, 4, 7, 14],
        "madd9" => vec![0, 3, 7, 14],
        "11" => vec![0, 7, 10, 14, 17],
        "m11" => vec![0, 3, 7, 10, 14, 17],
        "13" => vec![0, 4, 10, 14, 21],
        _ => return None,
    })
}

const NUMERALS: [&str; 7] = ["i", "ii", "iii", "iv", "v", "vi", "vii"];

/// A chord as its notes, lowest first. `text` is a symbol ("Am7", "F#maj7", "C/E") or a degree of the song's key
/// ("i", "VI", "iv7", "bVII": upper case major, lower case minor). The root lies in `octave` (5 holds middle C).
pub fn chord(text: &str, octave: u8, key: Option<Key>) -> Res<Vec<u8>> {
    let wrong = |why: &str| format!("\"{text}\" is not a chord{why}. Write a symbol like Am7, F#maj7, Csus4, C/E, or a degree of the key like i, VI, iv7, bVII.");
    let (body, bass) = match text.split_once('/') {
        Some((body, bass)) => (body, Some(pitch_class(bass).filter(|(_, rest)| rest.is_empty()).ok_or_else(|| wrong(": after the slash stands the bass note"))?.0)),
        None => (text, None),
    };
    let (root, mut tones) = match pitch_class(body).filter(|_| body.starts_with(|c: char| c.is_ascii_uppercase())) {
        Some((root, rest)) => (root, quality(rest).ok_or_else(|| wrong(": this kind of chord is not known here"))?),
        None => {
            let key = key.ok_or_else(|| wrong(": a degree needs a key, and the song has none. Set one with vodka_song (key), or write the chord by name"))?;
            let (flat, word) = body.strip_prefix('b').map_or((0, body), |rest| (1, rest));
            let letters: String = word.chars().take_while(|c| "iIvV".contains(*c)).collect();
            let degree = NUMERALS.iter().position(|n| *n == letters.to_lowercase()).ok_or_else(|| wrong(""))?;
            let scale = steps_of(key.scale);
            // A scale of five or six notes has no seventh degree: the degrees are counted in its seven-note parent.
            let parent: &[u8] = if scale.len() == 7 { scale } else if scale.contains(&4) { &[0, 2, 4, 5, 7, 9, 11] } else { &[0, 2, 3, 5, 7, 8, 10] };
            let root = (key.root + parent[degree] + 12 - flat) % 12;
            let rest = &word[letters.len()..];
            let minor = letters.chars().all(|c| c.is_lowercase());
            let kind = match (minor, rest) {
                (true, "") => "m".to_string(),
                (true, "o") | (true, "dim") => "dim".to_string(),
                (true, r) if r.starts_with("maj") || r.starts_with("sus") || r.starts_with("dim") || r.starts_with("add") => format!("m{r}").replace("msus", "sus").replace("mdim", "dim").replace("madd9", "madd9"),
                (true, r) => format!("m{r}"),
                (false, r) => r.to_string(),
            };
            (root, quality(&kind).ok_or_else(|| wrong(": this kind of chord is not known here"))?)
        }
    };
    let base = octave as i32 * 12 + root as i32;
    let mut notes: Vec<i32> = tones.drain(..).map(|t| base + t as i32).collect();
    if let Some(bass) = bass {
        // The bass goes under the chord, within an octave below its root.
        let low = base - ((root as i32 - bass as i32).rem_euclid(12)).max(1);
        notes.retain(|n| (n - low) % 12 != 0 || *n == low);
        notes.insert(0, if low == base { base - 12 } else { low });
    }
    if notes.iter().any(|n| !(0..=127).contains(n)) {
        return Err(wrong(": it does not fit on the keys in this octave"));
    }
    Ok(notes.into_iter().map(|n| n as u8).collect())
}

/// What `vodka_theory` says about a key: its notes and the chords that live in it.
pub fn describe(key: Key) -> String {
    let scale = steps_of(key.scale);
    let spelled = names_in(Some(key));
    let names: Vec<&str> = scale.iter().map(|s| spelled[(key.root + s) as usize % 12]).collect();
    let mut out = format!("{}: {}\n", key_name(key), names.join(" "));
    if scale.len() == 7 {
        out.push_str("Chords on its degrees:\n");
        for (i, _) in scale.iter().enumerate() {
            let at = |k: usize| (scale[(i + k) % 7] as i32 + if i + k >= 7 { 12 } else { 0 }) - scale[i] as i32;
            let (third, fifth, seventh) = (at(2), at(4), at(6));
            let (numeral, kind) = match (third, fifth) {
                (4, 7) => (NUMERALS[i].to_uppercase(), ""),
                (3, 7) => (NUMERALS[i].to_string(), "m"),
                (3, 6) => (format!("{}o", NUMERALS[i]), "dim"),
                _ => (format!("{}+", NUMERALS[i].to_uppercase()), "aug"),
            };
            let seven = match (third, fifth, seventh) {
                (4, 7, 11) => "maj7",
                (4, 7, 10) => "7",
                (3, 7, 10) => "m7",
                (3, 7, 11) => "mmaj7",
                (3, 6, 10) => "m7b5",
                (3, 6, 9) => "dim7",
                _ => "",
            };
            let root = spelled[(key.root + scale[i]) as usize % 12];
            out.push_str(&format!("  {numeral:<5} {root}{kind:<4} {}\n", if seven.is_empty() { String::new() } else { format!("(with seventh: {root}{seven})") }));
        }
    } else {
        out.push_str("A scale of fewer than seven notes: write chords by name, or use the degrees of its parent major or minor.\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_those_of_the_piano_roll() {
        assert_eq!(note("C5"), Ok(60));
        assert_eq!(note("a4"), Ok(57));
        assert_eq!(note("Bb3"), Ok(46));
        assert_eq!(note("F#0"), Ok(6));
        assert_eq!(note_in(60, None), "C5");
        // A key with flats is read with flats; one with sharps keeps them; without a key, sharps as on the keys.
        let (f_minor, e_major) = (key("F minor").expect("key"), key("E major").expect("key"));
        assert_eq!((note_in(56, Some(f_minor)), note_in(56, Some(e_major)), note_in(56, None)), ("Ab4".to_string(), "G#4".to_string(), "G#4".to_string()));
        assert_eq!(key_name(key("Bb minor").expect("key")), "Bb minor");
        assert_eq!(key_name(key("A# minor").expect("key")), "Bb minor", "five flats, not seven sharps");
        assert_eq!(key_name(key("G dorian").expect("key")), "G dorian");
        assert!(describe(key("G dorian").expect("key")).starts_with("G dorian: G A Bb C D E F"));
        assert!(describe(key("F# minor").expect("key")).starts_with("F# minor: F# G# A B C# D E"));
        assert!(note("H2").is_err() && note("C").is_err() && note("C11").is_err());
    }

    #[test]
    fn chords_by_name_and_by_degree() {
        let a_minor = key("A minor").expect("key");
        assert_eq!(a_minor, key("Am").expect("short"));
        assert_eq!(chord("Am7", 4, None), Ok(vec![57, 60, 64, 67]));
        assert_eq!(chord("i", 4, Some(a_minor)), Ok(vec![57, 60, 64]));
        assert_eq!(chord("VI", 4, Some(a_minor)), Ok(vec![53, 57, 60]), "F major");
        assert_eq!(chord("iv7", 4, Some(a_minor)), Ok(vec![50, 53, 57, 60]), "D minor 7");
        assert_eq!(chord("bII", 4, Some(a_minor)), Ok(vec![58, 62, 65]), "B flat major, the lowered second");
        assert_eq!(chord("C/E", 5, None), Ok(vec![52, 60, 67]), "the bass under it, its octave left out above");
        assert!(chord("i", 4, None).expect_err("no key").contains("needs a key"));
        assert!(chord("Xm", 4, None).is_err());
        assert!(describe(key("D dorian").expect("key")).contains("IV"));
    }
}
