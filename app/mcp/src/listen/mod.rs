//! Claude cannot hear. This measures the song instead and says in numbers what a listener would notice: how loud,
//! whether it clips, where in the range of hearing it lies, whether the hits sit on the grid, whether kick and bass
//! fight. Each number comes with what it means.
pub mod loud;
pub mod spectrum;
pub mod time;

use crate::Res;
use crate::doc::Desk;
use crate::edit::{bar, channel, text};
use crate::out::range_of;
use loud::db;
use serde_json::Value;
use vodkadaw_engine::model::Project;
use vodkadaw_engine::{Bank, Sound, render};

pub const RATE: f32 = 48_000.0;

fn is_kick(p: &Project, i: usize) -> bool {
    let c = &p.channels[i];
    let words = format!("{} {}", c.name, c.instrument.preset.as_deref().unwrap_or_default()).to_lowercase();
    c.instrument.kind == "drum" && (words.contains("kick") || words.contains("bombo")) && !c.mute
}
fn is_bass(p: &Project, i: usize) -> bool {
    let c = &p.channels[i];
    let words = format!("{} {}", c.name, c.instrument.preset.as_deref().unwrap_or_default()).to_lowercase();
    !is_kick(p, i) && !c.mute && (words.contains("bass") || words.contains("808") || words.contains("sub") || words.contains("bajo"))
}

/// The numbers of one recording, as lines of text. `start` and `end`: the ticks of the song it covers (the
/// recording itself is a little longer: the last notes ring out).
pub fn numbers(p: &Project, bank: &Bank, sound: &Sound, (start, end): (u32, u32), whole_mix: bool) -> String {
    let loudness = loud::loudness(sound);
    let (peak, real) = (sound.peak(), loud::true_peak(sound));
    let clipped = sound.data.iter().filter(|x| x.abs() >= 0.999).count();
    let rms = (sound.data.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / sound.data.len().max(1) as f64).sqrt();
    let mut out = format!("Length {:.1} s.\n", sound.seconds());
    let asked = end.saturating_sub(start) as f64 / 960.0 * 60.0 / p.bpm;
    // An excerpt of under three seconds has no loudest three seconds: the figure would be that of a padded window.
    let loudest = if asked >= 3.0 { format!(", loudest 3 s {:.1} LUFS", loudness.short_max) } else { String::new() };
    out.push_str(&format!("Loudness: {:.1} LUFS integrated{loudest}, range {:.1} LU.", loudness.integrated, loudness.range));
    out.push_str(match loudness.integrated {
        l if l > -8.0 => " Very loud: squashed, tiring. Pull the limiter's gain or the master down.\n",
        l if l > -16.0 => " A good level for a finished song (streaming plays at about -14).\n",
        l if l > -23.0 => " Quiet for a finished song: raise the master, or add a limiter with some gain as its last effect.\n",
        _ => " Very quiet: is something muted, or are the channels very low?\n",
    });
    out.push_str(&format!("Peaks: sample peak {:.1} dBFS, true peak {:.1} dBTP, {clipped} samples at full scale, crest {:.1} dB.", db(peak), db(real), db(peak) - 20.0 * rms.max(1e-9).log10()));
    out.push_str(if clipped > 8 || real > 1.0 {
        " CLIPPING: it distorts when written to a file. Put a limiter last on the Master (ceiling -1 dB) or lower the loudest strips.\n"
    } else if real > 0.9 {
        " Close to the top: a limiter with ceiling -1 dB on the Master keeps it safe.\n"
    } else {
        " No clipping.\n"
    });
    if sound.channels == 2 {
        let (mut ll, mut rr, mut lr) = (0f64, 0f64, 0f64);
        for f in sound.data.chunks_exact(2) {
            ll += (f[0] as f64).powi(2);
            rr += (f[1] as f64).powi(2);
            lr += f[0] as f64 * f[1] as f64;
        }
        let corr = if ll > 0.0 && rr > 0.0 { lr / (ll * rr).sqrt() } else { 1.0 };
        let (mid, side) = (ll + rr + 2.0 * lr, ll + rr - 2.0 * lr);
        out.push_str(&format!("Stereo: correlation {corr:.2} (1 mono, 0 very wide, below 0 parts vanish on one speaker), sides {:.1} dB under the middle, left to right {:.1} dB.\n", 10.0 * (mid.max(1e-12) / side.max(1e-12)).log10(), 10.0 * (ll.max(1e-12) / rr.max(1e-12)).log10()));
    }
    let windows = spectrum::windows(sound, spectrum::SIZE / 2);
    let shares = spectrum::balance(&windows, sound.rate);
    let bands: Vec<String> = spectrum::BANDS.iter().zip(shares).map(|((name, lo, hi), share)| format!("{name} ({lo:.0}-{hi:.0} Hz) {share:.1}")).collect();
    out.push_str(&format!("Balance, each band's share of the power in dB: {}.", bands.join(", ")));
    // Kick against bass, measured first: it tells who holds the lows when there are too many of them.
    let kicks: Vec<u32> = (0..p.channels.len()).filter(|i| is_kick(p, *i)).map(|i| p.channels[i].id).collect();
    let basses: Vec<u32> = (0..p.channels.len()).filter(|i| is_bass(p, *i)).map(|i| p.channels[i].id).collect();
    let fight = if whole_mix && !kicks.is_empty() && !basses.is_empty() {
        let range = Some((start, start + (sound.seconds().min(60.0) / 60.0 * p.bpm * 960.0) as u32));
        let kick = render(p, bank, RATE, range, Some(&kicks), &mut |_| true);
        let both: Vec<u32> = kicks.iter().chain(&basses).copied().collect();
        time::masking(&kick, &render(p, bank, RATE, range, Some(&both), &mut |_| true))
    } else {
        None
    };
    let mut advice = Vec::new();
    if whole_mix {
        if shares[0] > -3.0 {
            advice.push("the sub band (under 60 Hz) holds most of the power: boomy on big speakers, and it eats the headroom. Find out who holds it: listen to the kick alone and to the bass alone (only: [...]) and compare their sub share; then lower that one, shorten its decay, or cut it under 30 Hz");
        }
        if shares[0] < -25.0 && shares[1] < -12.0 { advice.push("thin: little below 250 Hz; give the kick or the bass more level") }
        if shares[2] > -4.0 { advice.push("muddy: much between 250 and 500 Hz; an eq cut around 300 Hz on pads or keys clears it") }
        if shares[4] < -30.0 && shares[5] < -35.0 { advice.push("dull: almost nothing above 2 kHz; open a filter, brighten a lead, or add hats") }
        if shares[4] > -6.0 { advice.push("harsh: much between 2 and 6 kHz; lower the lead or cut there") }
    }
    out.push_str(&if advice.is_empty() { "\n".to_string() } else { format!(" Notes: {}.\n", advice.join("; ")) });
    let timing = time::timing(sound, p.bpm, p.swing as f64, p.beats_per_bar, start);
    out.push_str(&format!("Rhythm: {} hits found, {:.1} a bar; half of them within {:.0} ms of the sixteenth grid{}, {:.0}% within 20 ms. (Sounds with a slow attack count as late: that is their nature.)\n", timing.onsets, timing.per_bar, timing.median_ms, if p.swing > 0.0 { " with the swing" } else { "" }, timing.on_grid * 100.0));
    if whole_mix {
        // Over time: the loudness of each part, to see whether the song goes anywhere.
        let whole = bar(p) as f64;
        let second_of = |tick: u32| (tick.saturating_sub(start)) as f64 / 960.0 * 60.0 / p.bpm;
        let mut parts = Vec::new();
        for (i, m) in p.markers.iter().enumerate() {
            // Each part only as far as it lies in what was asked for, and never past the song's last bar.
            let (begin, stop) = (m.at.max(start), p.markers.get(i + 1).map_or(end, |n| n.at).min(end));
            let (from, to) = (second_of(begin), second_of(stop));
            if stop <= begin || to - from < 3.0 {
                continue;
            }
            let part: Vec<f64> = loudness.short.iter().enumerate().filter(|(s, _)| (*s as f64 + 3.0) > from + 1.5 && (*s as f64 + 3.0) <= to + 1.5).map(|(_, l)| *l).collect();
            if !part.is_empty() {
                parts.push(format!("{} ({}bar {}) {:.1}", m.name, if m.at < start { "from " } else { "" }, (begin as f64 / whole) as u32 + 1, part.iter().sum::<f64>() / part.len() as f64));
            }
        }
        if parts.len() > 1 {
            out.push_str(&format!("Loudness by section, LUFS: {}. A song that moves is quieter in its intro and break than in its drop or chorus, by 4 dB and more.\n", parts.join(", ")));
        }
        if let Some(m) = fight {
            out.push_str(&format!("Kick and bass below 120 Hz: while the kick sounds, the bass is as loud as it {:.0}% of the time (bass {:+.1} dB against the kick).", m.share * 100.0, m.bass_over_kick_db));
            out.push_str(if m.share > 0.5 {
                " They mask each other: the kick loses its punch. Put a ducker (duck) on the bass's strip that listens to the kick's strip, move bass notes off the kick, or lower the bass.\n"
            } else if m.share > 0.2 {
                " Some overlap: fine for most styles; a light ducker on the bass tightens it.\n"
            } else {
                " They leave each other room.\n"
            });
        }
    }
    out
}

pub fn listen(desk: &mut Desk, args: &Value) -> Res<String> {
    let (p, bank) = desk.sound()?;
    let range = range_of(&p, args)?;
    let only: Option<Vec<u32>> = match &args["only"] {
        Value::Null => None,
        Value::Array(names) => Some(names.iter().map(|n| channel(&p, n).map(|i| p.channels[i].id)).collect::<Res<_>>()?),
        one => Some(vec![p.channels[channel(&p, one)?].id]),
    };
    if crate::look::song_end(&p) == 0 {
        return Err("There is nothing to hear: the playlist is empty. Put patterns into it with vodka_arrange, then listen.".to_string());
    }
    let sound = render(&p, &bank, RATE, range, only.as_deref(), &mut |_| true);
    if sound.peak() < 1e-5 {
        return Err("This part of the song is silent. Check with vodka_look that patterns with notes lie in these bars and that nothing is muted.".to_string());
    }
    let end = crate::look::song_end(&p);
    let (start, end) = range.map_or((0, end), |r| (r.0, r.1.min(end)));
    let mut out = match (&only, range) {
        (Some(ids), _) => format!("Listening to {} alone, through their strips and the master.\n", ids.iter().filter_map(|id| p.channels.iter().find(|c| c.id == *id)).map(|c| format!("\"{}\"", c.name)).collect::<Vec<_>>().join(", ")),
        (None, Some((a, b))) => format!("Listening to bars {} to {}.\n", a / bar(&p) + 1, b / bar(&p)),
        (None, None) => "Listening to the whole song.\n".to_string(),
    };
    out.push_str(&numbers(&p, &bank, &sound, (start, end), only.is_none()));
    if let Some(path) = text(args, "picture") {
        let file = vodkadaw_desk::files::target::plain(path)?;
        if !file.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) {
            return Err(format!("\"{path}\" is not a place for the picture. Give a full path that ends in .png."));
        }
        desk.may_write(&file, args["overwrite"] == true)?;
        let seconds_per_bar = 60.0 / p.bpm * p.beats_per_bar as f64;
        if let Some(folder) = file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        if !vodkadaw_desk::home::write_whole(&file, &spectrum::picture(&sound, seconds_per_bar)) {
            return Err(format!("The picture could not be written to {path}. Choose a folder you may write to."));
        }
        desk.wrote(&file);
        out.push_str(&format!("Picture of the spectrum: {path} (time left to right, 30 Hz at the bottom to 20 kHz at the top, a white tick every bar). Read it to see the song's shape.\n"));
    }
    Ok(out)
}
