//! Music as short text, both ways: what Claude writes becomes notes, and notes are shown as the same text, so a
//! pattern that was looked at can be changed and written back.
//!
//! Steps, for drums: one sign for each step of the grid. `x` a hit, `X` an accent, `o` a ghost note, `-` or `.`
//! nothing; spaces and `|` are only for the eye.
//!
//! Melody: tokens with spaces between them, played one after the other. `C5:1/4` a note and its length,
//! `A4+C5+E5:1/2` notes together, `[Am7]:1` or `[iv]4:1/2` a chord (by name, or by degree of the song's key; the
//! number after the bracket is the octave of its root), `r:1/8` a rest, `~:1/4` makes what came before longer.
//! A length stays until another is written. After the length: `!` short (half as long as its place), `@0.6` how
//! hard (0 to 1). `>` in front glides from the note before. `|` goes on to the next bar line.
use crate::Res;
use crate::theory::{chord, note, note_in};
use vodkadaw_engine::model::{Key, Note, PPQ, STEP, Ticks};

#[derive(Debug)]
pub struct Phrase {
    pub notes: Vec<Note>,
    pub len: Ticks,
}

const WHOLE: Ticks = PPQ * 4;

/// "1/16", "1/8t" (triplet), "1/4." (dotted), "1" (a whole note), "1.5b" (beats).
pub fn length(text: &str) -> Res<Ticks> {
    let wrong = || format!("\"{text}\" is not a length. Write 1, 1/2, 1/4, 1/8, 1/16 or 1/32, with a dot for half as long again (1/4.), a t for a triplet (1/8t), or a number of beats like 1.5b.");
    if let Some(beats) = text.strip_suffix('b') {
        let beats: f64 = beats.parse().map_err(|_| wrong())?;
        return if beats > 0.0 && beats <= 64.0 { Ok((beats * PPQ as f64).round() as Ticks) } else { Err(wrong()) };
    }
    let (body, scale) = if let Some(b) = text.strip_suffix('.') {
        (b, 1.5)
    } else if let Some(b) = text.strip_suffix('t') {
        (b, 2.0 / 3.0)
    } else {
        (text, 1.0)
    };
    let base = match body {
        "1" => WHOLE,
        "1/2" => WHOLE / 2,
        "1/4" => WHOLE / 4,
        "1/8" => WHOLE / 8,
        "1/16" => WHOLE / 16,
        "1/32" => WHOLE / 32,
        _ => return Err(wrong()),
    };
    Ok((base as f64 * scale).round() as Ticks)
}

fn length_name(ticks: Ticks) -> String {
    for base in ["1", "1/2", "1/4", "1/8", "1/16", "1/32"] {
        for end in ["", ".", "t"] {
            let name = format!("{base}{end}");
            if length(&name) == Ok(ticks) {
                return name;
            }
        }
    }
    format!("{}b", (ticks as f64 / PPQ as f64 * 1000.0).round() / 1000.0)
}

/// One sign for each step of `grid` ticks, on one note.
pub fn steps(text: &str, grid: Ticks, pitch: u8) -> Res<Phrase> {
    let mut notes = Vec::new();
    let mut at = 0;
    for sign in text.chars() {
        let v = match sign {
            'x' => 0.8,
            'X' => 1.0,
            'o' => 0.45,
            '-' | '.' => 0.0,
            ' ' | '|' | '\n' => continue,
            other => return Err(format!("\"{other}\" is no step. Use x (hit), X (accent), o (ghost) and - (nothing), one sign for each step; spaces and | are ignored. For notes of different pitch use \"notes\" instead of \"steps\".")),
        };
        if v > 0.0 {
            notes.push(Note { t: at, d: grid.min(STEP), n: pitch, v, p: 0.0, glide: false });
        }
        at += grid;
    }
    if at == 0 {
        return Err("The steps are empty. Write one sign for each step, like \"x---x---x---x---\".".to_string());
    }
    Ok(Phrase { notes, len: at })
}

pub fn melody(text: &str, bar: Ticks, key: Option<Key>) -> Res<Phrase> {
    let mut notes: Vec<Note> = Vec::new();
    let (mut at, mut len, mut last): (Ticks, Ticks, std::ops::Range<usize>) = (0, WHOLE / 4, 0..0);
    // Where the bar began that is being written, and which one it is: a bar line after more than a bar's worth of
    // notes is a slip of the count, and saying so is kinder than moving the rest of the tune a bar late.
    let (mut bar_start, mut bar_number) = (0, 1);
    for token in text.split_whitespace() {
        if token == "|" {
            if at > bar_start + bar {
                return Err(format!("Bar {bar_number} of the notes is {} beats long, but a bar has {}. Shorten a note or a rest in it, or take the | away.", (at - bar_start) as f64 / PPQ as f64, bar as f64 / PPQ as f64));
            }
            if at > bar_start {
                at = bar_start + bar;
                bar_start = at;
                bar_number += 1;
            }
            continue;
        }
        let (body, v) = match token.rsplit_once('@') {
            Some((body, v)) => (body, v.parse::<f32>().ok().filter(|v| *v > 0.0 && *v <= 127.0).map(|v| if v > 1.0 { v / 127.0 } else { v }).ok_or_else(|| format!("In \"{token}\": after @ stands how hard the note is hit, 0 to 1 (like @0.6)."))?),
            None => (token, 0.8),
        };
        let (body, short) = body.strip_suffix('!').map_or((body, false), |b| (b, true));
        let (what, glide) = body.strip_prefix('>').map_or((body, false), |b| (b, true));
        let what = match what.rsplit_once(':') {
            Some((what, l)) => {
                len = length(l).map_err(|e| format!("In \"{token}\": {e}"))?;
                what
            }
            None => what,
        };
        match what {
            "r" | "-" => {}
            "~" => {
                if last.is_empty() {
                    return Err(format!("\"{token}\" makes the note before it longer, but there is none before it."));
                }
                notes[last.clone()].iter_mut().for_each(|n| n.d += len);
            }
            _ => {
                let pitches = if let Some(inner) = what.strip_prefix('[') {
                    let (name, octave) = inner.split_once(']').ok_or_else(|| format!("In \"{token}\": a chord stands in brackets, like [Am7] or [iv]."))?;
                    let octave = if octave.is_empty() { 4 } else { octave.parse::<u8>().ok().filter(|o| *o <= 9).ok_or_else(|| format!("In \"{token}\": after the bracket stands the octave of the chord's root, 0 to 9."))? };
                    chord(name, octave, key)?
                } else {
                    what.split('+').map(note).collect::<Res<Vec<u8>>>().map_err(|e| format!("In \"{token}\": {e}"))?
                };
                last = notes.len()..notes.len() + pitches.len();
                let d = if short { (len / 2).max(1) } else { len };
                notes.extend(pitches.into_iter().map(|n| Note { t: at, d, n, v, p: 0.0, glide }));
            }
        }
        at += len;
    }
    if notes.is_empty() {
        return Err("There is no note in this text. Example: \"C5:1/4 E5 G5 r | [Am]:1\".".to_string());
    }
    Ok(Phrase { notes, len: at })
}

/// Whether a part reads best as steps: every note on one pitch, on the grid of sixteenths, a step long at most.
fn is_steps(notes: &[Note]) -> bool {
    notes.iter().all(|n| n.n == notes[0].n && n.t % STEP == 0 && n.d <= STEP)
}

/// A part of a pattern as text, bar by bar: steps for a drum, the melody notation for the rest. A part with notes
/// that overlap in ways the notation cannot say is listed note by note.
pub fn show(notes: &[Note], len: Ticks, bar: Ticks, key: Option<Key>) -> String {
    if notes.is_empty() {
        return "(empty)".to_string();
    }
    if is_steps(notes) {
        let mut out = String::new();
        for step in 0..len.div_ceil(STEP) {
            if step > 0 && (step * STEP) % bar == 0 {
                out.push('|');
            }
            out.push(match notes.iter().find(|n| n.t == step * STEP).map(|n| n.v) {
                None => '-',
                Some(v) if v > 0.9 => 'X',
                Some(v) if v < 0.6 => 'o',
                Some(_) => 'x',
            });
        }
        return format!("steps on {}: {out}", note_in(notes[0].n, key));
    }
    // Notes that start together and end together are one token; anything else must not overlap.
    let mut groups: Vec<(Ticks, Ticks, Vec<&Note>)> = Vec::new();
    for n in notes {
        match groups.last_mut() {
            Some((t, d, group)) if *t == n.t && *d == n.d => group.push(n),
            _ => groups.push((n.t, n.d, vec![n])),
        }
    }
    let sayable = groups.windows(2).all(|w| w[0].0 + w[0].1 <= w[1].0);
    if !sayable {
        let list: Vec<String> = notes.iter().map(|n| format!("{{\"t\":{},\"d\":{},\"n\":\"{}\",\"v\":{}}}", n.t, n.d, note_in(n.n, key), (n.v * 100.0).round() / 100.0)).collect();
        return format!("exact (ticks, 960 a beat): [{}]", list.join(","));
    }
    let mut out = String::new();
    let (mut at, mut len_now) = (0, 0);
    let push = |out: &mut String, what: String, d: Ticks, len_now: &mut Ticks| {
        out.push_str(&what);
        if d != *len_now {
            out.push_str(&format!(":{}", length_name(d)));
            *len_now = d;
        }
    };
    for (t, d, group) in &groups {
        while at < *t {
            // Up to the bar line first, so every bar starts on its line.
            let gap = (*t - at).min(bar - at % bar);
            push(&mut out, "r".to_string(), gap, &mut len_now);
            out.push(' ');
            at += gap;
            if at % bar == 0 {
                out.push_str("| ");
            }
        }
        let names: Vec<String> = group.iter().map(|n| note_in(n.n, key)).collect();
        push(&mut out, format!("{}{}", if group[0].glide { ">" } else { "" }, names.join("+")), *d, &mut len_now);
        if (group[0].v - 0.8).abs() > 0.02 {
            out.push_str(&format!("@{}", (group[0].v * 100.0).round() / 100.0));
        }
        out.push(' ');
        at = t + d;
        if at % bar == 0 && at < len {
            out.push_str("| ");
        }
    }
    format!("notes: {}", out.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_and_melody_become_notes() {
        let four = steps("x---x---|X-o-x---", STEP, 60).expect("steps");
        assert_eq!(four.len, 16 * STEP);
        assert_eq!(four.notes.iter().map(|n| n.t / STEP).collect::<Vec<_>>(), [0, 4, 8, 10, 12]);
        assert_eq!(four.notes[2].v, 1.0);
        assert!(steps("x-q-", STEP, 60).expect_err("q").contains("no step"));

        let bar = WHOLE;
        let tune = melody("C5:1/8 E5 G5! r | [Am7]:1/2 ~:1/2 | >A4:1/4.@0.5", bar, None).expect("melody");
        assert_eq!(tune.notes[0], Note { t: 0, d: 480, n: 60, v: 0.8, p: 0.0, glide: false });
        assert_eq!(tune.notes[2].d, 240, "short: half its place");
        let chord: Vec<_> = tune.notes[3..7].iter().map(|n| (n.t, n.d, n.n)).collect();
        assert_eq!(chord, [(bar, bar, 57), (bar, bar, 60), (bar, bar, 64), (bar, bar, 67)], "the next bar, and made longer by the tie");
        let last = tune.notes[7];
        assert_eq!((last.t, last.d, last.n, last.v, last.glide), (2 * bar, 1440, 57, 0.5, true));
        assert!(melody("C5:1/5", bar, None).expect_err("length").contains("not a length"));
        assert!(melody("~:1/4", bar, None).is_err());
        assert!(melody("C5:1/2 D5 E5 | F5", bar, None).expect_err("too long").contains("Bar 1 of the notes is 6 beats long"));
        assert_eq!(melody("C5:1 | D5:1 | E5", bar, None).expect("full bars").notes[2].t, 2 * bar, "a line after a full bar moves nothing");
    }

    #[test]
    fn what_is_shown_can_be_written_back() {
        let bar = WHOLE;
        for text in ["C5:1/8 E5 G5 r | A4+C5+E5:1/2 r:1/4 >D5@0.5", "r:1/4 C5:1/4. D5:1/8t"] {
            let first = melody(text, bar, None).expect("melody");
            let shown = show(&first.notes, 2 * bar, bar, None);
            let again = melody(shown.strip_prefix("notes: ").expect("as notes"), bar, None).expect("again");
            assert_eq!(first.notes, again.notes, "{shown}");
        }
        let drum = steps("x---o---X---x-x-", STEP, 48).expect("steps");
        assert_eq!(show(&drum.notes, drum.len, bar, None), "steps on C4: x---o---X---x-x-");
        // Two notes that overlap cannot be said one after the other.
        let over = [Note { t: 0, d: 960, n: 60, v: 0.8, p: 0.0, glide: false }, Note { t: 480, d: 960, n: 64, v: 0.8, p: 0.0, glide: false }];
        assert!(show(&over, bar, bar, None).starts_with("exact"));
    }
}
