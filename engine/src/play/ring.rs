//! A queue between two threads that never waits: one side only puts in, the other only takes out. The sound
//! thread may use both ends of such queues freely, because neither ever locks or asks for memory.
use std::cell::UnsafeCell;
use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

struct Ring<T> {
    slots: Box<[UnsafeCell<MaybeUninit<T>>]>,
    /// Where the next item is taken out. Only the taking side writes it.
    head: AtomicUsize,
    /// Where the next item is put in. Only the putting side writes it.
    tail: AtomicUsize,
}

// One thread writes a slot before it moves `tail` past it, the other reads it only after seeing that move:
// no slot is ever touched from both sides at once.
unsafe impl<T: Send> Send for Ring<T> {}
unsafe impl<T: Send> Sync for Ring<T> {}

impl<T> Drop for Ring<T> {
    fn drop(&mut self) {
        let (mut head, tail) = (*self.head.get_mut(), *self.tail.get_mut());
        while head != tail {
            unsafe { self.slots[head % self.slots.len()].get_mut().assume_init_drop() };
            head = head.wrapping_add(1);
        }
    }
}

pub struct Tx<T>(Arc<Ring<T>>);
pub struct Rx<T>(Arc<Ring<T>>);

pub fn ring<T>(room: usize) -> (Tx<T>, Rx<T>) {
    let slots = (0..room.max(1)).map(|_| UnsafeCell::new(MaybeUninit::uninit())).collect();
    let ring = Arc::new(Ring { slots, head: AtomicUsize::new(0), tail: AtomicUsize::new(0) });
    (Tx(ring.clone()), Rx(ring))
}

impl<T> Tx<T> {
    /// Gives the item back if the queue is full.
    pub fn push(&mut self, item: T) -> Result<(), T> {
        let ring = &*self.0;
        let tail = ring.tail.load(Ordering::Relaxed);
        if tail.wrapping_sub(ring.head.load(Ordering::Acquire)) >= ring.slots.len() {
            return Err(item);
        }
        unsafe { (*ring.slots[tail % ring.slots.len()].get()).write(item) };
        ring.tail.store(tail.wrapping_add(1), Ordering::Release);
        Ok(())
    }
}

impl<T> Rx<T> {
    pub fn pop(&mut self) -> Option<T> {
        let ring = &*self.0;
        let head = ring.head.load(Ordering::Relaxed);
        if head == ring.tail.load(Ordering::Acquire) {
            return None;
        }
        let item = unsafe { (*ring.slots[head % ring.slots.len()].get()).assume_init_read() };
        ring.head.store(head.wrapping_add(1), Ordering::Release);
        Some(item)
    }
}
