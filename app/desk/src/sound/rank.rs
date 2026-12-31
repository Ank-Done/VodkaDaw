//! The sound's thread asks the system to let it through. A buffer that comes late is a crackle, and a window that
//! redraws sixty times a second would otherwise push the sound aside.
//! Windows only: on a Mac the system's sound thread is real-time by itself, and Linux gives this to no plain program.
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

/// What the system says the sound thread's priority is, once it runs. `i32::MIN`: not known.
static PRIORITY: AtomicI32 = AtomicI32::new(i32::MIN);

/// The priority of the thread that fills the sound card, as the system counts it (Windows: 15 and more is above
/// everything a plain program gets). None before the first buffer, without a device, and on other systems.
pub fn sound_thread_priority() -> Option<i32> {
    Some(PRIORITY.load(Relaxed)).filter(|p| *p != i32::MIN)
}

/// Call it on the sound's thread, once.
#[cfg(windows)]
pub(crate) fn raise_this_thread() {
    use windows_sys::Win32::System::Threading as T;
    let name: Vec<u16> = "Pro Audio\0".encode_utf16().collect();
    let mut index = 0u32;
    // SAFETY: the name is a zero-ended UTF-16 string that lives through the call, the index a valid place.
    let task = unsafe { T::AvSetMmThreadCharacteristicsW(name.as_ptr(), &mut index) };
    if task == 0 {
        // No multimedia service: the highest a plain thread can ask for.
        // SAFETY: the pseudo handle of the calling thread is always valid.
        unsafe { T::SetThreadPriority(T::GetCurrentThread(), T::THREAD_PRIORITY_TIME_CRITICAL) };
    } else {
        // The handle is kept by the system until the thread ends, which is when the stream is closed.
        // SAFETY: the handle was given to this thread a few lines above.
        unsafe { T::AvSetMmThreadPriority(task, T::AVRT_PRIORITY_HIGH) };
    }
    // SAFETY: as above.
    PRIORITY.store(unsafe { T::GetThreadPriority(T::GetCurrentThread()) }, Relaxed);
}

#[cfg(not(windows))]
pub(crate) fn raise_this_thread() {}
