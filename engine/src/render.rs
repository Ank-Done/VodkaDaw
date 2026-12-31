//! Playing a project into memory, as fast as the machine can. It runs the same engine as the live sound.
use crate::model::{Project, Ticks};
use crate::plan::compile;
use crate::play::{engine, Transport};
use crate::sound::{Bank, Sound};
use std::sync::Arc;

/// In `only`, this stands for the audio clips of the playlist, which belong to no channel.
pub const AUDIO_CLIPS: u32 = u32::MAX;

/// Plays the song, or the ticks of `range`, and gives the sound back in stereo. After the last tick it goes on
/// until everything has rung out (at most 20 seconds). With `only`, just these channels are heard (and the audio
/// clips if `AUDIO_CLIPS` is among them): that makes stems. `tell` hears how far it is, 0 to 1, and stops the work
/// by answering false; what is done so far comes back.
pub fn render(p: &Project, bank: &Bank, rate: f32, range: Option<(Ticks, Ticks)>, only: Option<&[u32]>, tell: &mut dyn FnMut(f32) -> bool) -> Sound {
    let mut plan = compile(p, bank, rate);
    if let Some(only) = only {
        for c in &mut plan.channels {
            c.mute |= !only.contains(&c.id);
        }
        if !only.contains(&AUDIO_CLIPS) {
            plan.audio.clear();
        }
    }
    let rate = plan.rate;
    let (from, to) = range.map(|(a, b)| (a.min(b), a.max(b))).unwrap_or((0, plan.length));
    let end = plan.frame_of(to as f64);
    let frames = (end - plan.frame_of(from as f64)) as usize;
    let late = plan.latency;
    let (mut engine, mut remote) = engine(rate);
    // Play pauses by itself on the last frame: not one note of what comes after it is started.
    engine.pause_at(Some(end));
    remote.plan(Arc::new(plan));
    remote.transport(Transport::Loop(None));
    remote.transport(Transport::Seek(from));
    remote.transport(Transport::Play);

    const PIECE: usize = 4096;
    let mut data = Vec::with_capacity((frames + late + rate as usize) * 2);
    let mut piece = [0f32; PIECE * 2];
    let mut made = 0;
    let mut go_on = true;
    while made < frames && go_on {
        let n = PIECE.min(frames - made);
        engine.fill(&mut piece[..n * 2]);
        data.extend_from_slice(&piece[..n * 2]);
        made += n;
        go_on = tell(made as f32 / frames.max(1) as f32);
    }
    // The tail: until a quarter of a second has been quieter than 16 bit can hold.
    remote.transport(Transport::Pause);
    let (quiet_for, longest) = ((rate * 0.25) as usize, (rate * 20.0) as usize + late);
    let (mut quiet, mut tail) = (0, 0);
    while go_on && tail < longest && (quiet < quiet_for || tail < late) {
        let n = PIECE.min(longest - tail);
        engine.fill(&mut piece[..n * 2]);
        for frame in piece[..n * 2].chunks_exact(2) {
            quiet = if frame[0].abs().max(frame[1].abs()) < 2e-5 { quiet + 1 } else { 0 };
        }
        data.extend_from_slice(&piece[..n * 2]);
        tail += n;
    }
    // Silence at the very end is not part of the song; what effects held back at the start is cut off.
    let keep = (data.len() / 2).saturating_sub(quiet.min(tail)).max((made + late).min(data.len() / 2));
    data.truncate(keep * 2);
    data.drain(..(late * 2).min(data.len()));
    Sound::new(rate as u32, 2, data)
}
