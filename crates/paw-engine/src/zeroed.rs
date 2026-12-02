//! Zeroed sample buffers whose memory costs nothing until it is written.
//!
//! A long buffer is a private anonymous mapping of its own: the system
//! gives its pages zeroed, and a page takes memory only at its first
//! write. A buffer from the global allocator can reuse memory that the
//! program freed before, and then the allocator writes zeros on it: a
//! delay of 4 s then holds 2 MB from the start, also when it never
//! hears a sound. A short buffer stays on the heap, because a mapping
//! takes at least one page and one system call.
//!
//! Made and dropped on the main thread: a mapping and its release
//! (`munmap`) are system calls, which the audio thread does not make. The
//! allocation test of the engine does not see a release, so a drop on the
//! audio thread passes it: keep drops of devices on the main thread. The
//! first write of a page of a mapping is a page fault on the thread that
//! writes it, often the audio thread: the first sound of a delay costs one
//! fault for each 4 kB that it fills.

use std::ops::{Deref, DerefMut};
use std::ptr::NonNull;

/// A buffer of this many bytes or more is a mapping of its own.
const MAP_BYTES: usize = 64 * 1024;

/// `len` samples, all zero when made. It reads and writes as a slice.
///
/// The slice is kept as a pointer, so that a read on the audio thread
/// costs what a read of a `Box<[f32]>` costs, with no test of where the
/// memory came from.
pub(crate) struct Zeroed {
    /// The samples, owned by this buffer alone: from `Box::leak` when
    /// `map` is None, else inside `map`.
    samples: NonNull<[f32]>,
    map: Option<memmap2::MmapMut>,
}

// SAFETY: a `Zeroed` owns its samples alone, as a `Box<[f32]>` does, and moves between threads as a box can.
unsafe impl Send for Zeroed {}
// SAFETY: as above: `&Zeroed` gives only `&[f32]`.
unsafe impl Sync for Zeroed {}

impl Zeroed {
    pub(crate) fn new(len: usize) -> Self {
        let bytes = len * size_of::<f32>();
        if bytes < MAP_BYTES {
            let samples = NonNull::from(Box::leak(vec![0.0; len].into_boxed_slice()));
            return Self { samples, map: None };
        }
        let mut map = memmap2::MmapMut::map_anon(bytes).unwrap_or_else(|_| {
            std::alloc::handle_alloc_error(std::alloc::Layout::array::<f32>(len).expect("layout"))
        });
        let start = NonNull::new(map.as_mut_ptr().cast::<f32>()).expect("a mapping is not at address zero");
        Self { samples: NonNull::slice_from_raw_parts(start, len), map: Some(map) }
    }
}

impl Drop for Zeroed {
    fn drop(&mut self) {
        if self.map.is_none() {
            // SAFETY: without a mapping, `samples` came from `Box::leak` in `new`, and is freed only here.
            drop(unsafe { Box::from_raw(self.samples.as_ptr()) });
        }
    }
}

impl Deref for Zeroed {
    type Target = [f32];

    #[inline]
    fn deref(&self) -> &[f32] {
        // SAFETY: `samples` is valid and aligned for the life of `self` (a page start or a box), and any four bytes are an f32.
        unsafe { self.samples.as_ref() }
    }
}

impl DerefMut for Zeroed {
    #[inline]
    fn deref_mut(&mut self) -> &mut [f32] {
        // SAFETY: as in `deref`, and `&mut self` makes the borrow unique.
        unsafe { self.samples.as_mut() }
    }
}

impl std::fmt::Debug for Zeroed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Zeroed").field("len", &self.len()).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_and_a_long_buffer_start_at_zero_and_keep_what_is_written() {
        for (len, mapped) in [(16, false), (MAP_BYTES / size_of::<f32>() * 4, true)] {
            let mut buf = Zeroed::new(len);
            assert_eq!(buf.map.is_some(), mapped, "a buffer of {len} is a mapping of its own");
            assert_eq!(buf.len(), len, "the length of a buffer of {len}");
            assert!(buf.iter().all(|x| x.to_bits() == 0), "a new buffer of {len} is zero");
            buf[len - 1] = 0.5;
            assert_eq!(buf[len - 1].to_bits(), 0.5f32.to_bits(), "the last sample of {len} as written");
        }
    }
}
