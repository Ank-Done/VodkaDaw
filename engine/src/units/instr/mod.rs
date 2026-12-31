//! The instruments.
mod choir;
mod drum;
mod drum_kit;
mod drum_metal;
mod drum_modal;
mod drum_noise;
mod fm;
mod multi;
mod organ;
mod pluck;
mod sampler;
mod synth;
mod synth_voice;

use super::Instrument;
use crate::pack::Pack;
use crate::sound::Sound;
use std::sync::Arc;

pub(super) fn make(kind: &str, rate: f32, sample: Option<Arc<Sound>>, pack: Option<Arc<Pack>>) -> Option<Box<dyn Instrument>> {
    // The wave tables are made here, off the sound thread, before the first note needs them.
    crate::dsp::osc::tables();
    Some(match kind {
        "drum" => Box::new(drum::Drum::new(rate)),
        "synth" => Box::new(synth::Synth::new(rate)),
        "fm" => Box::new(fm::Fm::new(rate)),
        "pluck" => Box::new(pluck::Pluck::new(rate)),
        "organ" => Box::new(organ::Organ::new(rate)),
        "choir" => Box::new(choir::Choir::new(rate)),
        "sampler" => Box::new(sampler::Sampler::new(rate, sample)),
        "multi" => Box::new(multi::Multi::new(rate, pack)),
        _ => return None,
    })
}

/// What the instruments' voices have in common, so that they can share the way a voice is found for a new note.
trait Slot {
    fn done(&self) -> bool;
    fn released(&self) -> bool;
    fn age(&self) -> u32;
    fn dying(&self) -> bool;
    /// Fade out within 4 ms.
    fn kill(&mut self, rate: f32);
}

/// A voice for a new note: a free one; if `poly` notes sound already, the one let go longest ago (else the oldest)
/// is told to fade, and since there are a few more voices than notes, a free one is still there. A sounding voice
/// is never cut off, so taking one makes no click.
fn take<V: Slot>(voices: &mut [V], poly: usize, rate: f32) -> usize {
    if voices.iter().filter(|v| !v.done() && !v.dying()).count() >= poly {
        let oldest = (0..voices.len()).filter(|&i| !voices[i].done() && !voices[i].dying()).min_by_key(|&i| (!voices[i].released(), voices[i].age()));
        if let Some(i) = oldest {
            voices[i].kill(rate);
        }
    }
    match voices.iter().position(|v| v.done()) {
        Some(i) => i,
        None => (0..voices.len()).filter(|&i| voices[i].dying()).min_by_key(|&i| voices[i].age()).unwrap_or(0),
    }
}
