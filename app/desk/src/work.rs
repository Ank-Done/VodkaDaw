//! What the program knows about the state of the work, to keep copies of what is not saved.
use serde_json::Value;
use std::hash::{Hash, Hasher};
use std::time::Instant;

/// What the program knows about the state of the work, to keep copies of what is not saved.
#[derive(Default)]
pub struct Work {
    /// The project as it was when it was saved or opened, and as it is now. Fingerprints, not the projects.
    saved: Option<u64>,
    now: Option<u64>,
    copied: Option<u64>,
    copied_at: Option<Instant>,
    /// The file it was opened from or saved to.
    pub path: Option<String>,
    /// What the page says in its title, where a dot stands for unsaved work.
    pub page_says_unsaved: Option<bool>,
    /// The work of a sitting that died is on offer, and the person has done nothing yet: not taken it back, not
    /// begun or opened another song. While this holds, the copies are all there is of that work.
    pub offer_open: bool,
    /// What the window showed behind the question.
    behind_offer: Option<u64>,
}

pub fn fingerprint(project: &Value) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_vec(project).unwrap_or_default().hash(&mut hasher);
    hasher.finish()
}

impl Work {
    /// The screens sent a project. The first one after a start or after opening a file is what "saved" means.
    pub fn changed_to(&mut self, mark: u64) {
        self.now = Some(mark);
        self.saved.get_or_insert(mark);
        // The first project after an offer is what the window shows behind the question; any other one is the
        // person's answer, whichever it was.
        if self.offer_open && *self.behind_offer.get_or_insert(mark) != mark {
            self.offer_open = false;
        }
    }
    pub fn saved_as(&mut self, mark: u64, path: Option<String>) {
        (self.saved, self.path, self.offer_open) = (Some(mark), path, false);
    }
    /// A file was opened: the next project that comes is that file's.
    pub fn opened(&mut self, path: Option<String>) {
        (self.saved, self.now, self.path, self.offer_open) = (None, None, path, false);
    }
    /// Work of a sitting that died is offered back: nothing of it is saved. What the window shows meanwhile is
    /// not unsaved work, also before its title said so.
    pub fn nothing_saved(&mut self, path: Option<String>) {
        (self.saved, self.path) = (Some(0), path);
        (self.offer_open, self.behind_offer, self.page_says_unsaved) = (true, None, Some(false));
    }
    pub fn unsaved(&self) -> bool {
        self.now.is_some() && self.now != self.saved
    }
    /// True when a copy is due: something changed since the last save and since the last copy, and the last
    /// copy is `every` old. Never for what the page itself shows as saved: the loop a window starts with behind
    /// the question about a crash is not work, and a copy of it would be offered in place of the work next time.
    pub fn copy_due(&self, every: std::time::Duration) -> bool {
        self.page_says_unsaved != Some(false) && self.unsaved() && self.copied != self.now && self.copied_at.is_none_or(|at| at.elapsed() >= every)
    }
    pub fn copied(&mut self) {
        (self.copied, self.copied_at) = (self.now, Some(Instant::now()));
    }
    /// True when this sitting wrote copies that nobody could want back any more.
    pub fn stale(&self) -> bool {
        self.copied.is_some() && (self.page_says_unsaved == Some(false) || !self.unsaved())
    }
    /// The copies of this sitting were removed.
    pub fn forgot(&mut self) {
        (self.copied, self.copied_at) = (None, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn copies_are_due_only_while_something_changed() {
        let (a, b) = (fingerprint(&serde_json::json!({ "bpm": 120 })), fingerprint(&serde_json::json!({ "bpm": 121 })));
        assert_ne!(a, b);
        let mut work = Work::default();
        assert!(!work.unsaved() && !work.copy_due(Duration::ZERO));
        work.changed_to(a);
        assert!(!work.unsaved(), "the first project is the starting point");
        work.changed_to(b);
        assert!(work.unsaved() && work.copy_due(Duration::from_secs(60)));
        work.copied();
        assert!(!work.copy_due(Duration::ZERO), "nothing changed since the copy");
        work.changed_to(a);
        assert!(!work.unsaved(), "undone back to what was saved");
        work.changed_to(b);
        work.changed_to(fingerprint(&serde_json::json!({ "bpm": 122 })));
        assert!(!work.copy_due(Duration::from_secs(60)), "not yet a minute since the last copy");
        assert!(work.copy_due(Duration::ZERO));
        work.saved_as(work.now.unwrap_or(0), Some("a.vodka".into()));
        assert!(!work.unsaved());
        work.opened(None);
        work.nothing_saved(None);
        work.changed_to(a);
        assert!(work.unsaved(), "work that came back from a crash is unsaved");
    }

    /// A window that is closed while it still asks about the work of a crash must ask again next time: closing it
    /// is no answer, and the copies are the only place where that work is.
    #[test]
    fn an_offer_stays_open_until_the_person_does_something() {
        let (starter, lost, other) = (fingerprint(&serde_json::json!({ "name": "First song" })), fingerprint(&serde_json::json!({ "name": "Lost" })), fingerprint(&serde_json::json!({ "name": "New" })));
        let mut work = Work::default();
        assert!(!work.offer_open);
        work.nothing_saved(Some("C:/songs/lost.vodka".into()));
        assert!(work.offer_open);
        assert!(!work.copy_due(Duration::ZERO) || work.now.is_some(), "nothing to copy before a project came");
        work.changed_to(starter);
        work.changed_to(starter);
        assert!(work.offer_open, "the loop behind the question is no answer");
        assert!(!work.copy_due(Duration::ZERO), "and it is not copied, whatever the title says so far");
        work.changed_to(lost);
        assert!(!work.offer_open, "taken back, or another song begun: answered");
        let mut work = Work::default();
        work.nothing_saved(None);
        work.changed_to(starter);
        work.opened(Some("other.vodka".into()));
        assert!(!work.offer_open, "a file was opened: answered");
        let mut work = Work::default();
        work.nothing_saved(None);
        work.changed_to(starter);
        work.saved_as(other, Some("new.vodka".into()));
        assert!(!work.offer_open, "something was saved: answered");
    }

    /// The window shows the loop it starts with while it asks whether the work of a crashed sitting should come
    /// back. That loop is nobody's unsaved work: copied, it would be the newest copy, and after a second crash it
    /// would be offered in place of the work, under the name of the work's file.
    #[test]
    fn what_the_page_calls_saved_is_never_copied() {
        let (lost, starter) = (fingerprint(&serde_json::json!({ "name": "Lost" })), fingerprint(&serde_json::json!({ "name": "First song" })));
        let mut work = Work::default();
        work.nothing_saved(Some("C:/songs/lost.vodka".into()));
        work.page_says_unsaved = Some(false);
        work.changed_to(starter);
        assert!(!work.copy_due(Duration::ZERO), "the loop behind the question is not work to keep");
        // The person takes the work back: the page shows it with the dot of unsaved work.
        work.page_says_unsaved = Some(true);
        work.changed_to(lost);
        assert!(work.copy_due(Duration::ZERO), "work that came back is kept again");
    }

    /// A copy is for work that is not on the disk. Once the work is saved, or undone back to what is saved, or
    /// another project is opened, the copies of this sitting are older than the file: offered after a crash and
    /// saved, they would put old work over new.
    #[test]
    fn copies_are_stale_once_the_work_is_saved() {
        let (a, b) = (fingerprint(&serde_json::json!({ "bpm": 120 })), fingerprint(&serde_json::json!({ "bpm": 121 })));
        let mut work = Work::default();
        work.changed_to(a);
        assert!(!work.stale(), "nothing was copied yet");
        work.changed_to(b);
        work.copied();
        assert!(!work.stale(), "the copy is the only place where this work is");
        work.saved_as(b, Some("a.vodka".into()));
        assert!(work.stale(), "saved: the copy is not needed");
        work.forgot();
        assert!(!work.stale(), "removed copies are not removed again");
        // Changed, copied, then undone back to what is in the file.
        work.changed_to(a);
        work.copied();
        work.changed_to(b);
        assert!(work.stale(), "the same as the file again");
        work.forgot();
        // Changed, copied, then another project is opened without saving.
        work.changed_to(a);
        work.copied();
        work.opened(Some("other.vodka".into()));
        assert!(work.stale(), "the person left that work behind");
        work.forgot();
        // The page's word counts where the fingerprints do not agree.
        work.changed_to(a);
        work.changed_to(b);
        work.copied();
        work.page_says_unsaved = Some(false);
        assert!(work.stale(), "the page shows no unsaved work");
    }
}
