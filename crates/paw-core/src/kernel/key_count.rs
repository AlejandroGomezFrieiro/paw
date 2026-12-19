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
        self.taken.fetch_add(1, Ordering::Relaxed);
    }

    /// The counts now. `taken` is read first, so a key sent between the two
    /// reads counts as waiting and never as taken before it was sent.
    pub fn now(&self) -> Keys {
        let taken = self.taken.load(Ordering::Relaxed);
        let sent = self.sent.load(Ordering::Relaxed);
        Keys { sent, taken }
    }
}
