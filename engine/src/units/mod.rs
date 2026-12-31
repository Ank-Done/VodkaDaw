//! Instruments and effects. Each kind of the catalog has one type here that makes or changes sound; the mixer
//! knows them only through the two traits below.
pub mod catalog;
pub mod fx;
pub mod instr;
pub mod presets;
pub mod spec;
pub mod specs;

use crate::dsp::Ctx;
use crate::sound::Sound;
use std::sync::Arc;

/// A note that starts.
#[derive(Debug, Clone, Copy)]
pub struct NoteOn {
    pub key: u8,
    /// 0 to 1.
    pub vel: f32,
    /// -1 to 1, the note's own place besides the channel's.
    pub pan: f32,
    /// Slide into this note from the one that sounds, without a new attack.
    pub glide: bool,
    /// The channel's root: the key on which a drum or a sample sounds as it was made.
    pub root: u8,
}

/// Makes sound from notes. Everything here runs on the sound thread: no allocation, no lock, no file.
pub trait Instrument: Send {
    /// A real value for the parameter at this place of the catalog's list. It was cleaned before.
    fn set(&mut self, param: usize, value: f32);
    fn note_on(&mut self, note: &NoteOn);
    fn note_off(&mut self, key: u8);
    /// Lets all notes go. With `choke` they end within a few milliseconds, whatever their release.
    fn all_off(&mut self, choke: bool);
    /// Adds the next frames to both sides. Never more than `dsp::BLOCK` at a time.
    fn render(&mut self, ctx: &Ctx, left: &mut [f32], right: &mut [f32]);
    /// How many voices sound right now.
    fn voices(&self) -> u32;
    /// Silence at once and forget everything. Only called while the output is faded out.
    fn reset(&mut self);
}

/// Changes sound in place.
pub trait Effect: Send {
    fn set(&mut self, param: usize, value: f32);
    /// `key` is the sound of the strip this effect listens to, if it listens to one.
    fn process(&mut self, ctx: &Ctx, left: &mut [f32], right: &mut [f32], key: Option<(&[f32], &[f32])>);
    /// Forget all sound inside: tails, levels, phases.
    fn reset(&mut self);
}

/// Frames by which an effect of this kind gives its sound out late. The mixer makes all other ways wait as long.
pub fn latency(kind: &str, rate: f32) -> usize {
    match kind {
        "limiter" => fx::limiter_latency(rate),
        "tune" => fx::tune_latency(rate),
        _ => 0,
    }
}

/// A new instrument of a kind of the catalog, with every parameter at its default.
pub fn instrument(kind: &str, rate: f32, sample: Option<Arc<Sound>>) -> Option<Box<dyn Instrument>> {
    instr::make(kind, rate, sample, None)
}

/// The same for an instrument that plays a pack of recordings (`multi`).
pub fn instrument_from(kind: &str, rate: f32, sample: Option<Arc<Sound>>, pack: Option<Arc<crate::pack::Pack>>) -> Option<Box<dyn Instrument>> {
    instr::make(kind, rate, sample, pack)
}

pub fn effect(kind: &str, rate: f32) -> Option<Box<dyn Effect>> {
    fx::make(kind, rate)
}

/// Stands where a unit will be moved in from the plan before. It holds no memory, so making one costs nothing.
pub(crate) struct Nothing;
impl Instrument for Nothing {
    fn set(&mut self, _: usize, _: f32) {}
    fn note_on(&mut self, _: &NoteOn) {}
    fn note_off(&mut self, _: u8) {}
    fn all_off(&mut self, _: bool) {}
    fn render(&mut self, _: &Ctx, _: &mut [f32], _: &mut [f32]) {}
    fn voices(&self) -> u32 {
        0
    }
    fn reset(&mut self) {}
}
impl Effect for Nothing {
    fn set(&mut self, _: usize, _: f32) {}
    fn process(&mut self, _: &Ctx, _: &mut [f32], _: &mut [f32], _: Option<(&[f32], &[f32])>) {}
    fn reset(&mut self) {}
}
