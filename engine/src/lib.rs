//! Everything that makes sound in VodkaDaw. No window, no sound card, no files of its own choice: whoever uses this
//! crate gives it a project and gets samples back.
//!
//! - `model`: the project, as it stands in the file.
//! - `pack`: instruments made of recordings, handed over by whoever reads their files.
//! - `units`: instruments and effects, and the catalog that describes them to the screens.
//! - `plan`: from a project to what plays when (`compile`), off the sound thread.
//! - `play`: the sound thread's half (`Engine::fill`) and the program's half (`Remote`).
//! - `render`: playing into memory, with the same engine.
//! - `export`: wav, flac, stems and the games' format.
pub mod dsp;
pub mod export;
pub mod model;
pub mod pack;
pub mod plan;
pub mod play;
pub mod render;
pub mod sound;
pub mod units;

pub use plan::{compile, Plan};
pub use play::{engine, Engine, Mode, Remote, State, Transport};
pub use render::{render, AUDIO_CLIPS};
pub use sound::{Bank, Sound};
pub use units::catalog::catalog;
pub use pack::{Pack, PackInfo};
pub use units::spec::{fold, Catalog, Curve, Group, Param, Preset, Text, Unit};
