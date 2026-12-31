//! What the window program holds: the sitting (everything without a window, `vodkadaw-desk`) and the few things
//! that belong to the window itself.
use vodkadaw_desk::Session;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32};

pub struct Program {
    pub session: Arc<Session>,
    /// The page asks about unsaved work itself when the window is to close.
    pub close_by_page: AtomicBool,
    pub leaving: AtomicBool,
    /// How often the page called `start` and sent a project: what a rehearsal looks at to know that the page lives.
    pub page_starts: AtomicU32,
    pub page_projects: AtomicU32,
    /// Claude's link: the door (none when the system gave no port) and who answers at it.
    pub link: Option<vodkadaw_desk::link::Link>,
    pub page: Arc<crate::link::Page>,
}
