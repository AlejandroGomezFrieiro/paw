//! paw's allocator for the kernel's Lua state (ADR 0123, point 4). It
//! takes the place of the allocator of `mlua`, and counts the bytes that
//! Lua has in use and all bytes that Lua allocated, in atomics that another
//! thread can read. A benchmark counts what code allocates from the count
//! of all bytes, with no stop of the collector.
//!
//! It makes each block as the allocator of `mlua` does: from the global
//! allocator, with the alignment `ffi::SYS_MIN_ALIGN`. So it frees and
//! resizes the blocks that `mlua` made before [`install`]. It does not
//! call the allocator of `mlua`: a call through two allocators made a full
//! cycle of the collector 18 % slower.
//!
//! The allocator never returns NULL for an allocation: when the global
//! allocator fails, the process stops, as with the allocator of `mlua`.
//! So `mlua` keeps its fast path for each value that it makes
//! (`unlikely_memory_error`), and `Lua::set_memory_limit` is refused:
//! `mlua` finds no allocator of its own on the state.

use std::alloc::{self, Layout};
use std::os::raw::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use mlua::{Lua, ffi};

/// The counts of one Lua state. Only the thread that runs the state
/// writes them, so a load and a store do the work of an atomic add.
#[derive(Debug, Default)]
pub(crate) struct LuaHeap {
    /// The bytes that Lua has in use now: the count of LuaJIT's own
    /// `collectgarbage("count")`, in bytes.
    in_use: AtomicU64,
    /// All bytes that Lua allocated since the Lua state started: each new
    /// block, and each growth of a block. It never goes down. A reload
    /// makes a new state, with new counts from zero.
    allocated: AtomicU64,
}

impl LuaHeap {
    pub(crate) fn in_use(&self) -> u64 {
        self.in_use.load(Ordering::Relaxed)
    }

    pub(crate) fn allocated(&self) -> u64 {
        self.allocated.load(Ordering::Relaxed)
    }

    /// Count a block that went from `old` to `new` bytes.
    fn resize(&self, old: usize, new: usize) {
        let (old, new) = (old as u64, new as u64);
        let in_use = self.in_use.load(Ordering::Relaxed);
        self.in_use.store(in_use.wrapping_add(new).wrapping_sub(old), Ordering::Relaxed);
        if new > old {
            let allocated = self.allocated.load(Ordering::Relaxed);
            self.allocated.store(allocated + (new - old), Ordering::Relaxed);
        }
    }
}

/// The counts in the app data of the state. `mlua` drops the app data
/// after `lua_close`, so the counts outlive the last free.
struct Counts(Arc<LuaHeap>);

/// The layout of a block of `size` bytes, as the allocator of `mlua` makes
/// it. A size that no layout can hold stops the process: LuaJIT asks for
/// no such size.
fn layout(size: usize) -> Layout {
    Layout::from_size_align(size, ffi::SYS_MIN_ALIGN).unwrap_or_else(|_| std::process::abort())
}

/// The allocator of the state.
///
/// # Safety
///
/// `data` is the [`LuaHeap`] that [`install`] gave to `lua_setallocf`, and
/// the other arguments are as `lua_Alloc` gives them: `block` is null, or
/// a block of `old_size` bytes of this allocator or of the allocator of
/// `mlua`.
unsafe extern "C" fn counted(data: *mut c_void, block: *mut c_void, old_size: usize, new_size: usize) -> *mut c_void {
    // SAFETY: `install` gave the address of the counts that the state keeps until its end.
    let heap = unsafe { &*data.cast::<LuaHeap>() };
    if new_size == 0 {
        if !block.is_null() {
            // SAFETY: the block has `old_size` bytes, from the global allocator with this alignment.
            unsafe { alloc::dealloc(block.cast(), layout(old_size)) };
            heap.resize(old_size, 0);
        }
        return std::ptr::null_mut();
    }
    let new_layout = layout(new_size);
    let (moved, old) = if block.is_null() {
        // SAFETY: the size is not zero.
        (unsafe { alloc::alloc(new_layout) }, 0)
    } else {
        // SAFETY: the block has `old_size` bytes, from the global allocator with this alignment.
        (unsafe { alloc::realloc(block.cast(), layout(old_size), new_size) }, old_size)
    };
    if moved.is_null() {
        alloc::handle_alloc_error(new_layout);
    }
    heap.resize(old, new_size);
    moved.cast()
}

/// Put the counting allocator on the state, and give its counts. Call it
/// once for each state: the kernel calls it when it makes the state. Only
/// the allocator of `mlua` lets a limit of 0 be set, so the set tells that
/// the blocks so far come from the global allocator.
///
/// # Errors
///
/// When the blocks of the state do not come from the allocator of `mlua`
/// (LuaJIT made the state with its own allocator), or when `mlua` cannot
/// run a raw call.
pub(crate) fn install(lua: &Lua) -> mlua::Result<Arc<LuaHeap>> {
    lua.set_memory_limit(0)?;
    let mut state = std::ptr::null_mut();
    // SAFETY: the closure only copies the pointer of the state out.
    unsafe { lua.exec_raw::<()>((), |raw| state = raw)? };
    let heap = Arc::new(LuaHeap::default());
    heap.in_use.store(lua.used_memory() as u64, Ordering::Relaxed);
    let data = Arc::as_ptr(&heap).cast_mut().cast::<c_void>();
    lua.set_app_data(Counts(heap.clone()));
    // SAFETY: the state is alive while `lua` is borrowed, and `data` lives until `lua_close` ends.
    unsafe { ffi::lua_setallocf(state, counted, data) };
    Ok(heap)
}

/// The counts of the state, when [`install`] put the allocator on it.
pub(crate) fn of(lua: &Lua) -> Option<Arc<LuaHeap>> {
    lua.app_data_ref::<Counts>().map(|counts| counts.0.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A state with the allocator, its counts, and its collector stopped.
    fn counted_lua() -> (Lua, Arc<LuaHeap>) {
        let lua = Lua::new();
        let heap = install(&lua).expect("the allocator goes on");
        lua.gc_stop();
        (lua, heap)
    }

    #[test]
    fn the_bytes_in_use_are_the_count_of_luajit() {
        let (lua, heap) = counted_lua();
        lua.load("keep = {} for i = 1, 5000 do keep[i] = { tostring(i) } end").exec().unwrap();
        assert_eq!(heap.in_use(), lua.used_memory() as u64, "after the script");
        lua.load("keep = nil").exec().unwrap();
        lua.gc_collect().unwrap();
        assert_eq!(heap.in_use(), lua.used_memory() as u64, "after a full cycle");
    }

    #[test]
    fn a_script_that_frees_nothing_allocates_what_the_heap_grew() {
        let (lua, heap) = counted_lua();
        let grow: mlua::Function = lua
            .load("jit.off() return function(n) local list = {} for i = 1, n do list[i] = {} end return list end")
            .eval()
            .unwrap();
        let before = (heap.allocated(), lua.used_memory() as u64);
        let _list: mlua::Table = grow.call(3000).unwrap();
        let grown = lua.used_memory() as u64 - before.1;
        assert!(grown > 3000 * 32, "the tables are on the heap: {grown} bytes");
        assert_eq!(heap.allocated() - before.0, grown, "all bytes allocated");
    }

    #[test]
    fn a_state_with_the_allocator_of_paw_takes_no_second_one() {
        let (lua, _) = counted_lua();
        let Err(error) = install(&lua) else { panic!("a second allocator went on the state") };
        assert!(matches!(error, mlua::Error::MemoryControlNotAvailable), "{error:?}");
    }
}
