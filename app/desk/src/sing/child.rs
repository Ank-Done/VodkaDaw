//! The programs we start: the one that sings and the system's downloader. Neither may outlive VodkaDaw. A stop
//! ends them while we run; when we are closed or crash in the middle, nobody is left to do that, and a singing
//! program would go on for minutes with nobody to hear it. So Windows holds them for us: they are put into a job
//! object that ends its processes when its last handle closes, and ours closes when our process ends, however
//! it ends.
use std::process::{Child, Command};

/// A child process must not flash a console window over the music.
const NO_WINDOW: u32 = 0x0800_0000;
/// The singing program takes every core for as long as a line lasts. Below the normal priority it only gets what
/// the sound and the window leave over, so a song that plays meanwhile does not stutter.
const BELOW_NORMAL: u32 = 0x0000_4000;

/// A Windows job object: what is held by it ends when it is let go.
pub(crate) struct Leash(#[cfg(windows)] isize);

#[cfg(windows)]
impl Leash {
    pub(crate) fn new() -> Option<Self> {
        use windows_sys::Win32::System::JobObjects::{CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject};
        // SAFETY: plain calls of the system with a structure of our own that lives through the call.
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job == 0 {
                return None;
            }
            let leash = Leash(job);
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let set = SetInformationJobObject(job, JobObjectExtendedLimitInformation, std::ptr::from_ref(&limits).cast(), std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32);
            (set != 0).then_some(leash)
        }
    }

    /// Takes a child. What that child starts itself is held with it.
    pub(crate) fn hold(&self, child: &Child) -> bool {
        use std::os::windows::io::AsRawHandle;
        // SAFETY: both handles are open: ours for as long as `self` lives, the child's for as long as `child` does.
        unsafe { windows_sys::Win32::System::JobObjects::AssignProcessToJobObject(self.0, child.as_raw_handle() as isize) != 0 }
    }

    #[cfg(test)]
    pub(crate) fn holds(&self, child: &Child) -> bool {
        use std::os::windows::io::AsRawHandle;
        let mut inside = 0;
        // SAFETY: as in `hold`; the answer goes into a number of our own.
        unsafe { windows_sys::Win32::System::JobObjects::IsProcessInJob(child.as_raw_handle() as isize, self.0, &mut inside) != 0 && inside != 0 }
    }
}

#[cfg(windows)]
impl Drop for Leash {
    fn drop(&mut self) {
        // SAFETY: the handle is ours and is closed once.
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

#[cfg(not(windows))]
impl Leash {
    pub(crate) fn new() -> Option<Self> {
        None
    }
    pub(crate) fn hold(&self, _child: &Child) -> bool {
        false
    }
}

/// The one leash of this process. It is never let go by us: Windows does that when the process is gone.
fn ours() -> Option<&'static Leash> {
    static OURS: std::sync::OnceLock<Option<Leash>> = std::sync::OnceLock::new();
    OURS.get_or_init(Leash::new).as_ref()
}

/// Starts a program of ours without a window and on the leash. `quiet`: out of the music's way.
pub(crate) fn start(command: &mut Command, quiet: bool) -> std::io::Result<Child> {
    start_on(command, quiet, ours())
}

fn start_on(command: &mut Command, quiet: bool, leash: Option<&Leash>) -> std::io::Result<Child> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(if quiet { NO_WINDOW | BELOW_NORMAL } else { NO_WINDOW });
    }
    #[cfg(not(windows))]
    let _ = (quiet, NO_WINDOW, BELOW_NORMAL);
    let child = command.spawn()?;
    // Without a leash (a Windows that refuses us one) the child still runs: a stop and our own end of work end it.
    if let Some(leash) = leash {
        leash.hold(&child);
    }
    Ok(child)
}

/// A program of Windows that does nothing but wait a few seconds: a child that harms nobody, to try this on.
#[cfg(all(test, windows))]
pub(crate) fn waits(seconds: u32) -> Command {
    let system = std::path::PathBuf::from(std::env::var_os("SystemRoot").expect("Windows")).join("System32");
    let mut command = Command::new(system.join("ping.exe"));
    command.args(["-n", &(seconds + 1).to_string(), "127.0.0.1"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    command
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// How long the child takes to end, when it does within `most`.
    fn ends_within(child: &mut Child, most: Duration) -> Option<Duration> {
        let started = Instant::now();
        while started.elapsed() < most {
            if child.try_wait().expect("asked").is_some() {
                return Some(started.elapsed());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        None
    }

    #[test]
    fn a_child_ends_when_whoever_started_it_is_gone() {
        // A leash of the test's own stands for VodkaDaw: letting it go is what Windows does when our process ends.
        let leash = Leash::new().expect("a job object");
        let mut child = start_on(&mut waits(20), false, Some(&leash)).expect("started");
        assert!(ends_within(&mut child, Duration::from_millis(300)).is_none(), "it runs while we do");
        drop(leash);
        let ended = ends_within(&mut child, Duration::from_secs(5));
        let _ = child.kill();
        let _ = child.wait();
        assert!(ended.is_some(), "the child outlived the one that started it");
    }

    #[test]
    fn what_we_start_is_on_our_leash_and_out_of_the_musics_way() {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, GetPriorityClass};
        let mut child = start(&mut waits(20), true).expect("started");
        let held = ours().is_some_and(|leash| leash.holds(&child));
        // SAFETY: the child's handle is open while `child` lives.
        let priority = unsafe { GetPriorityClass(child.as_raw_handle() as isize) };
        let _ = child.kill();
        let _ = child.wait();
        assert!(held, "not held by our job object");
        assert_eq!(priority, BELOW_NORMAL_PRIORITY_CLASS);
    }
}
