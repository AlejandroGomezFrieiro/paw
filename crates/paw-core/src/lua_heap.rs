//! paw's allocator in front of the allocator of `mlua` for the kernel's
//! Lua state (ADR 0123, point 4). It counts the bytes that Lua has in use
//! and all bytes that Lua allocated, in atomics that another thread can
//! read. A benchmark counts what code allocates from the count of all
//! bytes, with no stop of the collector.
//!
//! The allocator never returns NULL for an allocation: it gives each
//! request to the allocator of `mlua`, which has no limit. So `mlua` keeps
//! its fast path for each value that it makes (`unlikely_memory_error`),
//! and `Lua::set_memory_limit` is refused: `mlua` finds no allocator of
//! its own on the state.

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
    /// All bytes that Lua allocated since the state started: each new
    /// block, and each growth of a block. It never goes down.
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
    fn resize(&self, old: u64, new: u64) {
        let in_use = self.in_use.load(Ordering::Relaxed);
        self.in_use.store(in_use.wrapping_add(new).wrapping_sub(old), Ordering::Relaxed);
        if new > old {
            let allocated = self.allocated.load(Ordering::Relaxed);
            self.allocated.store(allocated + (new - old), Ordering::Relaxed);
        }
    }
}

/// The user data of [`counted`]: the allocator of `mlua` that does the
/// work, and the counts. The Lua state keeps it in its app data, which
/// `mlua` drops after `lua_close`, so it outlives the last free.
struct Chain {
    next: ffi::lua_Alloc,
    next_data: *mut c_void,
    heap: Arc<LuaHeap>,
}

/// The allocator of the state: the allocator of `mlua` does the work, and
/// this one counts it.
///
/// # Safety
///
/// `data` is the [`Chain`] that [`install`] gave to `lua_setallocf`, and
/// the other arguments are as `lua_Alloc` gives them.
unsafe extern "C" fn counted(data: *mut c_void, block: *mut c_void, old_size: usize, new_size: usize) -> *mut c_void {
    // SAFETY: `install` gave the address of a `Chain` that the state keeps until its end.
    let chain = unsafe { &*data.cast::<Chain>() };
    let old = if block.is_null() { 0 } else { old_size as u64 };
    // SAFETY: the arguments of LuaJIT go unchanged to the allocator that the state had before.
    let moved = unsafe { (chain.next)(chain.next_data, block, old_size, new_size) };
    if new_size == 0 || !moved.is_null() {
        chain.heap.resize(old, new_size as u64);
    }
    moved
}

/// Put the counting allocator in front of the allocator of the state, and
/// give its counts. Call it once for each state: the kernel calls it when
/// it makes the state.
pub(crate) fn install(lua: &Lua) -> mlua::Result<Arc<LuaHeap>> {
    let mut state = std::ptr::null_mut();
    // SAFETY: the closure only copies the pointer of the state out.
    unsafe { lua.exec_raw::<()>((), |raw| state = raw)? };
    let heap = Arc::new(LuaHeap::default());
    heap.in_use.store(lua.used_memory() as u64, Ordering::Relaxed);
    let mut next_data = std::ptr::null_mut();
    // SAFETY: the state is alive while `lua` is borrowed.
    let next = unsafe { ffi::lua_getallocf(state, &raw mut next_data) };
    let chain = Box::new(Chain { next, next_data, heap: heap.clone() });
    let data = (&raw const *chain).cast_mut().cast::<c_void>();
    lua.set_app_data(chain);
    // SAFETY: `data` lives until `lua_close` ends, and each block goes on to the old allocator.
    unsafe { ffi::lua_setallocf(state, counted, data) };
    Ok(heap)
}

/// The counts of the state, when [`install`] put the allocator on it.
pub(crate) fn of(lua: &Lua) -> Option<Arc<LuaHeap>> {
    lua.app_data_ref::<Box<Chain>>().map(|chain| chain.heap.clone())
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
}
