//! The `malloc` of the C and C++ code in this process: each new block
//! starts as zeros.
//!
//! A plugin that reads a member that it never set gets what an earlier
//! block of the heap left there. Surge XT does: the first block after a
//! state modulates its effects with such a value, and a large one crashes
//! it. No order of the host's calls prevents that, since a plugin can read
//! such a member at any time.
//!
//! A program that defines a function of the C library exports it, and the
//! dynamic linker looks in the program first. So each library that takes its
//! memory from the C library takes it from here, and so does the `operator
//! new` of each C++ library. The memory is still of the C library's own
//! heap: its `free` and `realloc` take it. So this module changes no
//! `operator new` or `operator delete`, and a plugin that brings a pair of
//! its own keeps both.
//!
//! A large aligned block gets its zeros from the system, so it takes no
//! more memory than its plugin uses.
//!
//! Not zeros: the part that `realloc` adds, memory from `memalign`, and
//! memory of an allocator that a plugin brings.

use std::ffi::{c_int, c_void};

use libc::{EINVAL, ENOMEM};

/// `malloc(3)`, in zeros.
///
/// # Safety
///
/// None: it is `unsafe` as the C library declares it.
#[unsafe(no_mangle)]
unsafe extern "C" fn malloc(size: usize) -> *mut c_void {
    // SAFETY: `calloc` takes any size.
    unsafe { libc::calloc(1, size) }
}

/// `aligned_alloc(3)`, in zeros: the aligned `operator new` calls it.
#[unsafe(no_mangle)]
extern "C" fn aligned_alloc(alignment: usize, size: usize) -> *mut c_void {
    aligned_zeros(alignment, size).unwrap_or_else(|error| {
        // SAFETY: the address is that of this thread's `errno`.
        unsafe { *libc::__errno_location() = error };
        std::ptr::null_mut()
    })
}

/// `posix_memalign(3)`, in zeros.
///
/// # Safety
///
/// `out` is valid for a write of one pointer.
#[unsafe(no_mangle)]
unsafe extern "C" fn posix_memalign(out: *mut *mut c_void, alignment: usize, size: usize) -> c_int {
    if !alignment.is_multiple_of(size_of::<*mut c_void>()) {
        return EINVAL;
    }
    match aligned_zeros(alignment, size) {
        Ok(zeros) => {
            // SAFETY: the caller gives a place for one pointer.
            unsafe { out.write(zeros) };
            0
        }
        Err(error) => error,
    }
}

/// `size` zeros of the C library's heap at a multiple of `alignment`, or
/// the error number.
fn aligned_zeros(alignment: usize, size: usize) -> Result<*mut c_void, c_int> {
    if !alignment.is_power_of_two() {
        return Err(EINVAL);
    }
    // SAFETY: the alignment is a power of two.
    let block = unsafe { libc::memalign(alignment, size) };
    if block.is_null() {
        return Err(ENOMEM);
    }
    // SAFETY: the block is new and has `size` bytes.
    unsafe { fill_with_zeros(block.cast(), size) };
    Ok(block)
}

/// The size from which a block gets zeros from the system. The C library
/// maps a block of this size for itself at first (`M_MMAP_THRESHOLD` of
/// `mallopt(3)`), so most of its pages are new and take no memory yet.
const LARGE: usize = 128 * 1024;

/// Writes zeros on `block`. The whole pages of a large block go back to
/// the system, which gives zeros at the next use of each: a plugin that
/// reserves a large pool pays only for the pages that it uses.
///
/// # Safety
///
/// `block` has `size` bytes that nothing else uses, from a private and
/// anonymous map, as all of the heap of the C library is.
unsafe fn fill_with_zeros(block: *mut u8, size: usize) {
    // SAFETY: `sysconf` takes any name.
    let page = usize::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).unwrap_or(LARGE);
    let head = block.addr().next_multiple_of(page) - block.addr();
    let pages = size.saturating_sub(head) / page * page;
    // SAFETY: the pages are inside the block, and the caller gives a block with no content to keep.
    let given_back = size >= LARGE && unsafe { libc::madvise(block.add(head).cast(), pages, libc::MADV_DONTNEED) } == 0;
    // SAFETY: each write is inside the `size` bytes: `head + pages` is not more than `size` when
    // the block is large, because a page is smaller than `LARGE`.
    unsafe {
        if given_back {
            block.write_bytes(0, head);
            block.add(head + pages).write_bytes(0, size - head - pages);
        } else {
            block.write_bytes(0, size);
        }
    }
}
