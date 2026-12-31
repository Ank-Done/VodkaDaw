//! Every failure is a sentence that a person understands, in the language of the screens. The screens say which
//! language that is when they start; until then it is Spanish, the first language of the program.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn set_language(language: &str) {
    ENGLISH.store(language.to_ascii_lowercase().starts_with("en"), Relaxed);
}

pub fn english() -> bool {
    ENGLISH.load(Relaxed)
}

/// The sentence in the language of the screens.
pub fn say(es: &str, en: &str) -> String {
    if english() { en.to_string() } else { es.to_string() }
}

/// A sentence with the name of a file or the system's own words at its end.
pub fn say_with(es: &str, en: &str, detail: impl std::fmt::Display) -> String {
    format!("{} ({detail})", say(es, en))
}

/// A result whose failure is already a sentence for the person.
pub type Said<T> = Result<T, String>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_is_said_in_the_language_of_the_screens() {
        set_language("en");
        assert_eq!(say("El archivo no existe.", "The file does not exist."), "The file does not exist.");
        set_language("es-MX");
        assert_eq!(say("El archivo no existe.", "The file does not exist."), "El archivo no existe.");
        assert_eq!(say_with("No se pudo leer.", "It could not be read.", "x.wav"), "No se pudo leer. (x.wav)");
    }
}
