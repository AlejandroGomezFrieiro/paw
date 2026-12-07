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
//!
//! The allocator also keeps the cap of the heap (`paw.opt.lua_memory`).
//! At the cap an allocation does not fail: the allocator sets the flag
//! "over the cap" and sets the hook of the watchdog at once
//! ([`crate::watchdog::arm`]). The hook stops the callback that runs, in
//! Lua code. So the cap bounds Lua code, not one call of C or Rust: one
//! call can allocate any size before the hook comes.

use std::alloc::{self, Layout};
use std::os::raw::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use mlua::{Lua, ffi};

/// The bytes over the heap at a stop that the stopped callback, the
/// message line and a save can use (ADR 0123, point 4).
const RESERVE: u64 = 64 << 20;

/// The counts and the cap of one Lua state. Only the thread that runs the
/// state writes them, so a load and a store do the work of an atomic add.
#[derive(Debug)]
pub(crate) struct LuaHeap {
    /// The bytes that Lua has in use now: the count of LuaJIT's own
    /// `collectgarbage("count")`, in bytes.
    in_use: AtomicU64,
    /// All bytes that Lua allocated since the Lua state started: each new
    /// block, and each growth of a block. It never goes down. A reload
    /// makes a new state, with new counts from zero.
    allocated: AtomicU64,
    /// The cap in bytes (`paw.opt.lua_memory`), or `u64::MAX` for no cap.
    cap: AtomicU64,
    /// An allocation that takes the heap over this count of bytes sets
    /// `over`. It is the cap, or after a stop the heap at the stop and
    /// [`RESERVE`], until the end of a turn with the heap under the cap.
    limit: AtomicU64,
    /// The heap passed `limit`, and no stop took the reserve yet. The
    /// allocator sets it, and [`LuaHeap::is_over`] clears it when the heap
    /// is under the limit again.
    over: AtomicBool,
}

impl Default for LuaHeap {
    fn default() -> Self {
        Self {
            in_use: AtomicU64::new(0),
            allocated: AtomicU64::new(0),
            cap: AtomicU64::new(u64::MAX),
            limit: AtomicU64::new(u64::MAX),
            over: AtomicBool::new(false),
        }
    }
}

impl LuaHeap {
    pub(crate) fn in_use(&self) -> u64 {
        self.in_use.load(Ordering::Relaxed)
    }

    pub(crate) fn allocated(&self) -> u64 {
        self.allocated.load(Ordering::Relaxed)
    }

    /// Set the cap in bytes (`None`: no cap). A reserve of a stop ends.
    pub(crate) fn set_cap(&self, cap: Option<u64>) {
        let cap = cap.unwrap_or(u64::MAX);
        self.cap.store(cap, Ordering::Relaxed);
        self.limit.store(cap, Ordering::Relaxed);
        self.over.store(false, Ordering::Relaxed);
    }

    /// Whether an allocation took the heap over its limit, and the heap
    /// is still over it.
    pub(crate) fn is_over(&self) -> bool {
        if !self.over.load(Ordering::Relaxed) {
            return false;
        }
        if self.in_use() > self.limit.load(Ordering::Relaxed) {
            return true;
        }
        self.over.store(false, Ordering::Relaxed);
        false
    }

    /// The hook stops a callback: when the heap is over its limit, the
    /// limit rises to the heap now and [`RESERVE`], and the cap comes back
    /// for the message. `None` when the heap is not over its limit.
    pub(crate) fn stop(&self) -> Option<u64> {
        if !self.is_over() {
            return None;
        }
        let cap = self.cap.load(Ordering::Relaxed);
        self.limit.store(self.in_use().max(cap).saturating_add(RESERVE), Ordering::Relaxed);
        self.over.store(false, Ordering::Relaxed);
        Some(cap)
    }

    /// The end of a turn: a heap under its cap gives the reserve of a stop
    /// back. Gives whether the reserve stays, because the heap is still
    /// over the cap.
    pub(crate) fn release(&self) -> bool {
        let cap = self.cap.load(Ordering::Relaxed);
        if self.limit.load(Ordering::Relaxed) == cap {
            return false;
        }
        if self.in_use() > cap {
            return true;
        }
        self.limit.store(cap, Ordering::Relaxed);
        false
    }

    /// Count a block that went from `old` to `new` bytes.
    fn resize(&self, old: usize, new: usize) {
        let (old, new) = (old as u64, new as u64);
        let in_use = self.in_use.load(Ordering::Relaxed).wrapping_add(new).wrapping_sub(old);
        self.in_use.store(in_use, Ordering::Relaxed);
        if new > old {
            let allocated = self.allocated.load(Ordering::Relaxed);
            self.allocated.store(allocated + (new - old), Ordering::Relaxed);
            if in_use > self.limit.load(Ordering::Relaxed) {
                self.pass_limit();
            }
        }
    }

    /// The heap passed its limit: the flag, and the hook once for each
    /// time the flag goes on.
    #[cold]
    fn pass_limit(&self) {
        if !self.over.swap(true, Ordering::Relaxed) {
            crate::watchdog::arm();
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

    /// Keep a string of `mib` MiB in the global `keep` of `lua`.
    fn keep(lua: &Lua, mib: u64) {
        lua.load(format!("keep = string.rep('x', {})", mib << 20)).exec().unwrap();
    }

    /// A state with the allocator, its counts, and a cap 1 MiB over its
    /// heap now.
    fn capped_lua() -> (Lua, Arc<LuaHeap>, u64) {
        let (lua, heap) = counted_lua();
        let cap = heap.in_use() + (1 << 20);
        heap.set_cap(Some(cap));
        (lua, heap, cap)
    }

    #[test]
    fn a_stop_lets_the_heap_grow_by_the_reserve_past_the_heap_at_the_stop() {
        let (lua, heap, cap) = capped_lua();
        keep(&lua, 2);
        assert!(heap.is_over(), "a heap past its cap is over it");
        assert_eq!(heap.stop(), Some(cap), "the stop gives the cap for the message");
        assert!(!heap.is_over(), "the stop takes the reserve");
        lua.load("more = string.rep('y', 32 * 1024 * 1024)").exec().unwrap();
        assert!(!heap.is_over(), "32 MiB more are in the reserve");
        lua.load("more = more .. string.rep('z', 32 * 1024 * 1024)").exec().unwrap();
        assert!(heap.is_over(), "64 MiB more are past the reserve");
    }

    #[test]
    fn the_reserve_of_a_stop_ends_at_the_end_of_a_turn_under_the_cap() {
        let (lua, heap, _) = capped_lua();
        keep(&lua, 2);
        assert!(heap.stop().is_some(), "the stop");
        assert!(heap.release(), "the reserve stays while the heap is over the cap");
        lua.load("keep = nil").exec().unwrap();
        lua.gc_collect().unwrap();
        assert!(!heap.release(), "a heap under the cap gives the reserve back");
        keep(&lua, 2);
        assert!(heap.is_over(), "the cap holds again");
    }

    #[test]
    fn a_state_with_the_allocator_of_paw_takes_no_second_one() {
        let (lua, _) = counted_lua();
        let Err(error) = install(&lua) else { panic!("a second allocator went on the state") };
        assert!(matches!(error, mlua::Error::MemoryControlNotAvailable), "{error:?}");
    }
}
