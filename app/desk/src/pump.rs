//! Sixty times a second: where the music is and how loud, sent to the screens. Only while something moves, and
//! once more when it stops, so that the meters fall to nothing and a window with a silent project costs nothing.
use crate::desk::Studio;
use vodkadaw_engine::State;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

const STEP: Duration = Duration::from_micros(16_667);

fn moves(now: &State, before: &State) -> bool {
    now.playing || now.voices > 0 || now.at != before.at || now.playing != before.playing || now.count > 0.0 || now.count != before.count || now.strips.iter().any(|s| s[0] > 1e-4 || s[1] > 1e-4) || now.channels.iter().any(|c| *c > 1e-4)
}

/// Runs until `quit`. `send` gets every state worth showing.
pub fn run(studio: Arc<Studio>, quit: Arc<AtomicBool>, send: impl Fn(&State) + Send + 'static) {
    let _ = std::thread::Builder::new().name("vodkadaw-state".into()).spawn(move || {
        let mut before = State::default();
        let mut moved = false;
        let mut next = Instant::now();
        while !quit.load(Relaxed) {
            let now = studio.desk().look();
            let moving = moves(&now, &before);
            // One more after the last movement: the state at rest.
            if moving || moved || now.strips.len() != before.strips.len() || now.channels.len() != before.channels.len() {
                send(&now);
            }
            moved = moving;
            before = now;
            next += STEP;
            let wait = next.saturating_duration_since(Instant::now());
            if wait.is_zero() {
                // The computer stood still for a while. No burst to catch up.
                next = Instant::now();
            }
            std::thread::sleep(wait.max(Duration::from_millis(1)));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::hold;
    use crate::files::project::tests::small_project;
    use vodkadaw_engine::Transport;
    use std::sync::Mutex;

    /// The page shows the beats of a count-in that are left. Nothing else moves while it counts.
    #[test]
    fn a_count_in_is_worth_telling() {
        let rest = State::default();
        assert!(!moves(&rest, &rest));
        let counting = State { count: 1900.0, ..State::default() };
        assert!(moves(&counting, &rest));
        assert!(moves(&rest, &counting), "and so is its end");
    }

    #[test]
    fn states_go_out_while_the_music_moves_and_stop_when_it_rests() {
        let studio = Studio::new(48_000);
        studio.set_project(small_project(), 1);
        let (quit, seen) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(Vec::<State>::new())));
        let list = seen.clone();
        run(studio.clone(), quit.clone(), move |s| hold(&list).push(s.clone()));
        std::thread::sleep(Duration::from_millis(250));
        assert!(hold(&seen).len() <= 2, "a project at rest sends next to nothing: {}", hold(&seen).len());

        // Stand in for the sound card: 480 frames every 10 ms for half a second.
        studio.desk().transport(Transport::Play);
        let mut out = vec![0.0f32; 480 * 2];
        let start = Instant::now();
        for i in 0..50u32 {
            hold(&studio.engine).fill(&mut out);
            std::thread::sleep((start + Duration::from_millis(10) * (i + 1)).saturating_duration_since(Instant::now()));
        }
        let playing = hold(&seen).iter().filter(|s| s.playing).count();
        assert!((20..=36).contains(&playing), "about 60 a second for half a second, got {playing}");
        assert!(hold(&seen).windows(2).all(|w| w[1].at >= w[0].at), "the place only moves forward");

        studio.desk().transport(Transport::Stop);
        for _ in 0..200 {
            hold(&studio.engine).fill(&mut out);
        }
        std::thread::sleep(Duration::from_millis(300));
        let after = hold(&seen).len();
        std::thread::sleep(Duration::from_millis(300));
        assert!(hold(&seen).len() <= after + 1, "silence sends nothing: {} then {}", after, hold(&seen).len());
        assert!(!hold(&seen).last().expect("a last state").playing);
        quit.store(true, Relaxed);
        studio.quit();
    }
}
