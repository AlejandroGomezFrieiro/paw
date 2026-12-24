//! The `operator new` of the C++ plugins that this program loads: each
//! object starts as zeros.
//!
//! A plugin that reads a member that it never set gets what an earlier
//! block of the heap left there. Surge XT does: the first block after a
//! state modulates its effects with such a value, and a large one crashes
//! it. No order of the host's calls prevents that, since a plugin can read
//! such a member at any time. A plugin that brings an `operator new` of its
//! own keeps it, and so does memory with an alignment above that of `malloc`.
//!
//! A program takes part when it exports the symbol
//! (`--export-dynamic-symbol`, in the build script of `paw`): the dynamic
//! linker looks in the program before it looks in the C++ library.

use std::ffi::c_void;
use std::mem::transmute;

/// The signature of `operator new(std::size_t)`, which can throw.
type OperatorNew = extern "C-unwind" fn(usize) -> *mut c_void;

/// `operator new(std::size_t)`. The plain `operator delete` of the C++
/// library is `free`, so it frees this memory. The library's `new[]` and
/// `new (std::nothrow)` call this function too.
#[unsafe(export_name = "_Znwm")]
extern "C-unwind" fn operator_new(size: usize) -> *mut c_void {
    // SAFETY: `calloc` takes any size.
    let zeros = unsafe { libc::calloc(size.max(1), 1) };
    if zeros.is_null() { without_memory(size) } else { zeros }
}

/// Fail as C++ asks: the library's own `operator new` calls the new
/// handler of the plugin, then throws `std::bad_alloc` to it.
#[cold]
fn without_memory(size: usize) -> *mut c_void {
    // SAFETY: the names are C strings. `RTLD_NOLOAD` gives only the library that the plugin has
    // loaded, and its `_Znwm` is the `operator new` of the C++ ABI, with this signature. A null
    // address is `None`.
    let library_new = unsafe {
        let library = libc::dlopen(c"libstdc++.so.6".as_ptr(), libc::RTLD_LAZY | libc::RTLD_NOLOAD);
        if library.is_null() {
            None
        } else {
            transmute::<*mut c_void, Option<OperatorNew>>(libc::dlsym(library, c"_Znwm".as_ptr()))
        }
    };
    library_new.map_or_else(|| std::process::abort(), |new| new(size))
}
