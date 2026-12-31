//! A MIDI keyboard: its notes go straight to the engine and, with their time, to the screens for recording.
use crate::desk::hold;
use crate::say::{Said, say, say_with};
use midir::{Ignore, MidiInput, MidiInputConnection};
use std::sync::Mutex;

const CLIENT: &str = "VodkaDaw";

#[derive(Default)]
pub struct Midi {
    open: Mutex<Option<(String, MidiInputConnection<()>)>>,
}

/// A key that went down or up. Velocity 0 is up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Key {
    pub note: u8,
    pub velocity: f32,
}

/// Note on and note off out of the bytes of one MIDI message, on any of the sixteen MIDI channels. Everything
/// else (wheels, pedals, clock) is not for us yet.
pub fn key_of(message: &[u8]) -> Option<Key> {
    let (&status, &note, &velocity) = (message.first()?, message.get(1)?, message.get(2)?);
    if note > 127 || velocity > 127 {
        return None;
    }
    match status & 0xF0 {
        0x90 if velocity > 0 => Some(Key { note, velocity: f32::from(velocity) / 127.0 }),
        // "Note on" with velocity 0 is how many keyboards say "note off".
        0x90 | 0x80 => Some(Key { note, velocity: 0.0 }),
        _ => None,
    }
}

fn input() -> Said<MidiInput> {
    let mut input = MidiInput::new(CLIENT).map_err(|e| say_with("El sistema no da acceso a los teclados MIDI.", "The system gives no access to MIDI keyboards.", e))?;
    input.ignore(Ignore::All);
    Ok(input)
}

/// The names of the MIDI inputs that are plugged in.
pub fn inputs() -> Vec<String> {
    let Ok(input) = input() else { return Vec::new() };
    input.ports().iter().filter_map(|port| input.port_name(port).ok()).collect()
}

impl Midi {
    pub fn name(&self) -> Option<String> {
        hold(&self.open).as_ref().map(|(name, _)| name.clone())
    }

    pub fn close(&self) {
        // Taken out first and closed outside the lock: closing waits for a callback that may be running.
        let old = hold(&self.open).take();
        drop(old);
    }

    /// Opens the input with this name; `None` closes. `on_key` runs on the system's MIDI thread: it must be quick.
    pub fn open(&self, name: Option<&str>, on_key: impl Fn(Key) + Send + 'static) -> Said<Option<String>> {
        self.close();
        let Some(name) = name.filter(|n| !n.is_empty()) else { return Ok(None) };
        let input = input()?;
        let port = input.ports().into_iter().find(|port| input.port_name(port).is_ok_and(|n| n == name)).ok_or_else(|| say("Este teclado MIDI ya no está conectado.", "This MIDI keyboard is not plugged in any more."))?;
        let connection = input
            .connect(
                &port,
                "vodkadaw-in",
                move |_stamp, message, ()| {
                    if let Some(key) = key_of(message) {
                        on_key(key);
                    }
                },
                (),
            )
            .map_err(|e| say_with("No se pudo abrir el teclado MIDI. Puede que otro programa lo tenga.", "The MIDI keyboard could not be opened. Another program may hold it.", e))?;
        *hold(&self.open) = Some((name.to_string(), connection));
        Ok(Some(name.to_string()))
    }

    /// True when the keyboard that is open has been pulled out. It is closed then.
    pub fn lost(&self) -> bool {
        let Some(name) = self.name() else { return false };
        if inputs().contains(&name) {
            return false;
        }
        self.close();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_read_out_of_midi_bytes() {
        assert_eq!(key_of(&[0x90, 60, 127]), Some(Key { note: 60, velocity: 1.0 }));
        assert_eq!(key_of(&[0x93, 61, 64]).map(|k| k.note), Some(61), "any MIDI channel");
        assert_eq!(key_of(&[0x90, 60, 0]), Some(Key { note: 60, velocity: 0.0 }), "note on with 0 is note off");
        assert_eq!(key_of(&[0x80, 60, 40]), Some(Key { note: 60, velocity: 0.0 }));
        assert_eq!(key_of(&[0xB0, 64, 127]), None, "a pedal");
        assert_eq!(key_of(&[0xE0, 0, 64]), None, "the wheel");
        assert_eq!(key_of(&[0x90, 60]), None);
        assert_eq!(key_of(&[0x90, 200, 10]), None);
        assert_eq!(key_of(&[]), None);
    }

    #[test]
    fn a_keyboard_that_is_not_there_gives_a_sentence() {
        crate::say::set_language("en");
        let midi = Midi::default();
        assert_eq!(midi.open(None, |_| {}), Ok(None));
        // No computer has an input of this name. Whether the system has MIDI at all or not, this is a sentence.
        assert!(midi.open(Some("no such keyboard 7f3a"), |_| {}).is_err());
        assert!(!midi.lost() && midi.name().is_none());
        let _ = inputs();
    }
}
