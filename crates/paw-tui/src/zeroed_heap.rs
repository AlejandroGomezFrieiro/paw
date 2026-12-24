//! The `malloc` of the C and C++ code in this process: each new block
//! starts as zeros.
//!
//! A plugin that reads a member that it never set gets what an earlier
//! block of the heap left there. Surge XT does: the first block after a
//! state modulates its effects with such a value, and a large one crashes
//! it. No order of the host's calls prevents that, since a plugin can read
//! such a member at any time.
//!
//! The dynamic linker looks in the program before it looks in the C
//! library, so each library that takes its memory from the C library takes
//! it from here, and so does the `operator new` of each C++ library. The
//! memory is still of the C library's own heap: its `free` and `realloc`
//! take it. So this module changes no `operator new` or `operator delete`,
//! and a plugin that brings a pair of its own keeps both.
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
    unsafe { block.write_bytes(0, size) };
    Ok(block)
}
