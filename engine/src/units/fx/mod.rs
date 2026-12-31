//! The effects.
pub mod delay;
pub mod drive;
pub mod dynamics;
pub mod eq;
pub mod filter;
pub mod limiter;
pub mod phaser;
pub mod reverb;
pub mod space;

use super::Effect;

/// How late the limiter gives its sound out: the 2 ms it looks ahead, and the few samples it needs on each side
/// to rebuild the wave between two of them.
pub fn limiter_latency(rate: f32) -> usize {
    (rate * 0.002).round() as usize + limiter::REACH
}

pub(super) fn make(kind: &str, rate: f32) -> Option<Box<dyn Effect>> {
    crate::dsp::osc::tables();
    Some(match kind {
        "eq" => Box::new(eq::Eq::new(rate)),
        "filter" => Box::new(filter::Filter::new(rate)),
        "comp" => Box::new(dynamics::Comp::new(rate)),
        "duck" => Box::new(dynamics::Duck::new(rate)),
        "reverb" => Box::new(reverb::Reverb::new(rate)),
        "delay" => Box::new(delay::Echo::new(rate)),
        "chorus" => Box::new(delay::Chorus::new(rate)),
        "phaser" => Box::new(phaser::Phaser::new(rate)),
        "drive" => Box::new(drive::Drive::new(rate)),
        "gate" => Box::new(space::Gate::new(rate)),
        "width" => Box::new(space::Width::new(rate)),
        "limiter" => Box::new(limiter::Limiter::new(rate)),
        _ => return None,
    })
}
