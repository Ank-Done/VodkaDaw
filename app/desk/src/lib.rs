//! VodkaDaw without its window. `Session` is the whole program as the screens see it: every command of
//! docs/plan.md is one of its methods, and what it has to say on its own (where the music is, a lost device, a
//! key of a keyboard, how far an export is) goes out through `Tell`.
pub mod ask;
pub mod big;
pub mod desk;
pub mod export;
pub mod files;
pub mod home;
pub mod link;
pub mod mic;
pub mod midi;
pub mod packs;
pub mod pump;
pub mod say;
pub mod session;
pub mod sing;
pub mod sound;
pub mod work;

pub use session::{Session, Start};

use vodkadaw_engine::model::Project;
use say::Said;
use serde_json::Value;

/// Where events go: the name of the event ("engine", "sound", "midi", "export") and what it carries.
/// It is called from several threads and must come back quickly.
pub trait Tell: Send + Sync + 'static {
    fn tell(&self, event: &str, what: Value);
}

impl<F: Fn(&str, Value) + Send + Sync + 'static> Tell for F {
    fn tell(&self, event: &str, what: Value) {
        self(event, what)
    }
}

/// The project as the engine reads it. What the screens send is checked by them first, so a failure here is a
/// fault in the program and not something the person did.
pub fn project_of(value: Value) -> Said<Project> {
    serde_json::from_value(value).map_err(|e| say::say_with("El programa no entendió el proyecto de la ventana.", "The program did not understand the project from the window.", e))
}
