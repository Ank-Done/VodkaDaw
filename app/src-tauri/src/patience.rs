//! The first window of a program. The part of the system that draws the page (WebView2 on Windows) refuses now and
//! then for a moment, for example while a copy that just closed still holds its folder. A program that gives up there
//! ends without a word, and the person sees nothing at all. So the first window is tried again for a while, and when it
//! never comes the person is told. (The same rule as in the games, `apps/kit/src/patience.rs` there.)
use std::time::{Duration, Instant};

/// How long the first window is tried, and the pause between two tries.
pub const FIRST_WINDOW: Duration = Duration::from_secs(10);
pub const PAUSE: Duration = Duration::from_millis(400);

/// Calls `open` until it works or `most` has gone by. The last fault is the one that comes back.
pub fn patiently<T, E>(most: Duration, pause: Duration, mut open: impl FnMut() -> Result<T, E>) -> Result<T, E> {
    let began = Instant::now();
    loop {
        match open() {
            Err(_) if began.elapsed() + pause < most => std::thread::sleep(pause),
            done => return done,
        }
    }
}

/// What the person reads when the window never came: in both languages, because the page that knows theirs never opened.
pub fn no_window(name: &str, why: &str) -> String {
    let english = format!(
        "{name} could not open its window. The part of the system that draws it (on Windows: Microsoft Edge WebView2) did not answer.\n\n\
         Start {name} again in a moment. If that does not help, restart the computer."
    );
    let spanish = format!(
        "{name} no pudo abrir su ventana. La parte del sistema que la dibuja (en Windows: Microsoft Edge WebView2) no respondió.\n\n\
         Vuelve a abrir {name} en un momento. Si no ayuda, reinicia la computadora."
    );
    format!("{english}\n\n{spanish}\n\n{why}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_that_comes_at_the_third_try_is_a_window() {
        let mut tries = 0;
        let got = patiently(Duration::from_secs(5), Duration::from_millis(1), || {
            tries += 1;
            if tries < 3 { Err("busy") } else { Ok(tries) }
        });
        assert_eq!(got, Ok(3));
    }

    #[test]
    fn one_that_never_comes_gives_its_last_fault_and_does_not_wait_for_ever() {
        let (began, mut tries) = (Instant::now(), 0);
        let got: Result<(), String> = patiently(Duration::from_millis(60), Duration::from_millis(10), || {
            tries += 1;
            Err(format!("busy {tries}"))
        });
        assert_eq!(got, Err(format!("busy {tries}")));
        assert!(tries >= 2 && began.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn the_person_reads_it_in_both_languages_with_the_reason_at_the_end() {
        let text = no_window("VodkaDaw", "0x800700AA");
        assert!(text.contains("could not open its window") && text.contains("no pudo abrir su ventana"));
        assert!(text.ends_with("0x800700AA"));
    }
}
