//! The keys that the terminal sent and the kernel did not take yet. While
//! the kernel thread is in one long turn, it draws nothing. The thread that
//! writes frames to the terminal reads these counts and shows that keys
//! wait, so a key that runs late does not look lost.

use std::sync::atomic::{AtomicU64, Ordering};

/// How many keys came on the kernel's channel, and how many of them the
/// kernel took. Other threads read it. The kernel's sender
/// ([`crate::KernelSender`]) and the kernel thread count.
#[derive(Debug, Default)]
pub struct KeyCount {
    sent: AtomicU64,
    taken: AtomicU64,
}

/// The counts of a [`KeyCount`] at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    pub sent: u64,
    pub taken: u64,
}

impl Keys {
    /// The keys that the kernel did not take yet.
    #[must_use]
    pub fn waiting(self) -> u64 {
        self.sent.saturating_sub(self.taken)
    }
}

impl KeyCount {
    /// Count a key that goes to the kernel.
    pub fn sent(&self) {
        self.sent.fetch_add(1, Ordering::Relaxed);
    }

    /// Count a key that the kernel took.
    pub fn taken(&self) {
        self.taken.fetch_add(1, Ordering::Release);
    }

    /// The counts now. A key is counted as sent before it goes on the
    /// channel, so the kernel takes it after the count. `taken` is read
    /// first, with the order of its count: the read of `sent` then sees
    /// each key that was taken, and a key never shows as taken and not sent.
    #[must_use]
    pub fn now(&self) -> Keys {
        let taken = self.taken.load(Ordering::Acquire);
        let sent = self.sent.load(Ordering::Relaxed);
        Keys { sent, taken }
    }
}
