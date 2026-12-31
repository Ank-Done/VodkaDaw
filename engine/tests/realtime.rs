//! The sound thread may never wait: `Engine::fill` asks for no memory and gives none back, whatever happens
//! around it. Here every request for memory is counted while `fill` runs.
mod common;
use common::*;
use vodkadaw_engine::model::Target;
use vodkadaw_engine::{compile, engine, Bank, Mode, Sound, Transport};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

struct Counting;
static ASKED: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    static WATCH: Cell<bool> = const { Cell::new(false) };
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if WATCH.with(|w| w.get()) {
            ASKED.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if WATCH.with(|w| w.get()) {
            ASKED.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.dealloc(ptr, layout) }
    }
}
#[global_allocator]
static COUNTING: Counting = Counting;

#[test]
fn fill_asks_for_no_memory() {
    let mut p = big(2);
    let bank = Bank::new();
    let (mut engine, mut remote) = engine(RATE);
    let mut buf = vec![0f32; 512 * 2];
    let mut loud = 0f32;
    let mut fill = |engine: &mut vodkadaw_engine::Engine, times: usize| {
        for _ in 0..times {
            WATCH.with(|w| w.set(true));
            engine.fill(&mut buf);
            WATCH.with(|w| w.set(false));
            loud = buf.iter().fold(loud, |m, v| m.max(v.abs()));
        }
    };
    // Everything a person does while the song plays: a new plan with fewer and with more in it, knobs, keys,
    // seeks, loops, modes, a sound to listen to, stop and start.
    fill(&mut engine, 3);
    remote.plan(Arc::new(compile(&p, &bank, RATE)));
    remote.transport(Transport::Play);
    fill(&mut engine, 60);
    remote.param(&Target::Channel { id: 11, param: "cutoff".into() }, 900.0);
    remote.param(&Target::Strip { id: 3, param: "volumeDb".into() }, -6.0);
    remote.note(13, 64, 0.9);
    fill(&mut engine, 20);
    remote.note(13, 64, 0.0);
    p.channels.remove(4);
    p.mixer[2].slots.clear();
    p.mixer[5].slots.push(slot("reverb", &[]));
    p.channels[10].strip = 6;
    // The voice tuner follows the pitch of what comes through it and lays it down again in grains: on a strip
    // that sounds, so that it finds a tone to work on.
    p.mixer[6].slots.push(slot("tune", &[("speed", 1.0), ("key", 1.0), ("scale", 1.0)]));
    remote.plan(Arc::new(compile(&p, &bank, RATE)));
    fill(&mut engine, 30);
    p.channels.push(channel(77, "synth", &[("voices1", 7.0)]));
    p.bpm = 90.0;
    remote.plan(Arc::new(compile(&p, &bank, RATE)));
    remote.transport(Transport::Seek(1920));
    fill(&mut engine, 30);
    remote.transport(Transport::Loop(Some((0, 960))));
    remote.transport(Transport::Mode(Mode::Pattern(3)));
    remote.audition(Some(Arc::new(Sound::new(48_000, 1, vec![0.1; 4000]))));
    fill(&mut engine, 60);
    remote.audition(None);
    remote.transport(Transport::Mode(Mode::Song));
    remote.transport(Transport::Metronome(true));
    fill(&mut engine, 30);
    remote.transport(Transport::Stop);
    fill(&mut engine, 10);
    remote.transport(Transport::Play);
    fill(&mut engine, 30);
    remote.state();
    assert!(loud > 0.05, "this test should make sound");
    assert_eq!(ASKED.load(Ordering::Relaxed), 0, "fill asked for memory or gave some back");
}
