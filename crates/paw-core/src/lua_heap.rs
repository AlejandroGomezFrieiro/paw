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
//!
//! While the heap is over its cap, it has a reserve: the limit is the
//! heap at the first stop and the room of the reserve ([`reserve_of`]),
//! and no later stop moves it higher. The heap at the first stop is over
//! the cap only by the last allocation, which can be one large call of C.
//! So the heap that Lua code makes stays under the cap, that call and the
//! reserve. When the heap stays over its cap after the collector ran, the
//! heap is full ([`LuaHeap::set_full`]): only a save and a quit run, and
//! the kernel draws the screen with no Lua.

use std::alloc::{self, Layout};
use std::os::raw::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use mlua::{Lua, ffi};

/// The most bytes over the heap at the first stop that a save and a quit
/// can use (ADR 0123, point 4).
const RESERVE: u64 = 64 << 20;

/// The room of the reserve for the cap `cap`: [`RESERVE`], or a quarter of
/// a cap under 256 MiB, so that a small cap has a small reserve.
fn reserve_of(cap: u64) -> u64 {
    RESERVE.min(cap / 4)
}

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
    /// `over`. It is the cap, or the heap at the first stop and the room
    /// of [`reserve_of`] while the heap is over the cap and has its
    /// reserve.
    limit: AtomicU64,
    /// The heap passed `limit`, and no stop took the reserve yet. The
    /// allocator sets it, and [`LuaHeap::over_or_release`] clears it when
    /// the heap is under the cap again.
    over: AtomicBool,
    /// The heap stayed over its cap after the collector ran: only the
    /// reserve runs, and the screen is drawn with no Lua.
    full: AtomicBool,
    /// A start of a callback ran the full cycles of the collector after
    /// the last stop, and the heap stayed over its cap: the next starts do
    /// not run them again. A stop and a heap under its cap clear it.
    swept: AtomicBool,
    /// The full cycles of the collector that the admission of the kernel
    /// ran since the state started (`crate::admission`).
    cycles: AtomicU64,
}

impl Default for LuaHeap {
    fn default() -> Self {
        Self {
            in_use: AtomicU64::new(0),
            allocated: AtomicU64::new(0),
            cap: AtomicU64::new(u64::MAX),
            limit: AtomicU64::new(u64::MAX),
            over: AtomicBool::new(false),
            full: AtomicBool::new(false),
            swept: AtomicBool::new(false),
            cycles: AtomicU64::new(0),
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

    /// The cap in bytes, or `u64::MAX` for no cap.
    pub(crate) fn cap(&self) -> u64 {
        self.cap.load(Ordering::Relaxed)
    }

    /// Set the cap in bytes (`None`: no cap). A reserve ends.
    pub(crate) fn set_cap(&self, cap: Option<u64>) {
        let cap = cap.unwrap_or(u64::MAX);
        self.cap.store(cap, Ordering::Relaxed);
        self.release();
    }

    /// Whether the heap is over its cap. A heap under its cap releases the
    /// reserve: the limit is the cap again, the flag goes off, and the heap
    /// is not full.
    pub(crate) fn over_or_release(&self) -> bool {
        if self.in_use() > self.cap.load(Ordering::Relaxed) {
            return true;
        }
        self.release();
        false
    }

    /// The end of a time over the cap.
    fn release(&self) {
        self.limit.store(self.cap.load(Ordering::Relaxed), Ordering::Relaxed);
        self.over.store(false, Ordering::Relaxed);
        self.full.store(false, Ordering::Relaxed);
        self.swept.store(false, Ordering::Relaxed);
    }

    /// Whether the full cycles of the collector are due: the first time
    /// after a stop or after a time under the cap. Each later call gives
    /// false until then.
    pub(crate) fn sweep_due(&self) -> bool {
        !self.swept.swap(true, Ordering::Relaxed)
    }

    /// Count one full cycle of the collector.
    pub(crate) fn count_cycle(&self) {
        self.cycles.fetch_add(1, Ordering::Relaxed);
    }

    /// The full cycles of the collector that [`LuaHeap::count_cycle`]
    /// counted.
    pub(crate) fn cycles(&self) -> u64 {
        self.cycles.load(Ordering::Relaxed)
    }

    /// The heap stayed over its cap after the collector ran. The heap gets
    /// its reserve. Gives the cap, and whether the heap was not full
    /// before.
    pub(crate) fn set_full(&self) -> (u64, bool) {
        let cap = self.take_reserve();
        (cap, !self.full.swap(true, Ordering::Relaxed))
    }

    /// Whether the heap is full ([`LuaHeap::set_full`]).
    pub(crate) fn is_full(&self) -> bool {
        self.full.load(Ordering::Relaxed)
    }

    /// Whether the heap is full and still over its cap. Changes nothing:
    /// the kernel reads it between turns.
    pub(crate) fn still_full(&self) -> bool {
        self.is_full() && self.in_use() > self.cap.load(Ordering::Relaxed)
    }

    /// An allocation took the heap past its limit, and no stop took the
    /// reserve yet.
    pub(crate) fn passed_limit(&self) -> bool {
        self.over.load(Ordering::Relaxed)
    }

    /// The hook stops a callback: when an allocation took the heap past its
    /// limit and the heap is still over the cap, the heap gets its
    /// reserve, and the cap comes back for the message. `None` otherwise.
    pub(crate) fn stop(&self) -> Option<u64> {
        if !self.over.load(Ordering::Relaxed) || !self.over_or_release() {
            return None;
        }
        self.swept.store(false, Ordering::Relaxed);
        Some(self.take_reserve())
    }

    /// The first stop of a time over the cap sets the limit to the heap
    /// now and the room of [`reserve_of`]; a later stop keeps it. The flag
    /// goes off.
    /// Gives the cap.
    fn take_reserve(&self) -> u64 {
        let cap = self.cap.load(Ordering::Relaxed);
        if self.limit.load(Ordering::Relaxed) == cap {
            self.limit.store(self.in_use().max(cap).saturating_add(reserve_of(cap)), Ordering::Relaxed);
        }
        self.over.store(false, Ordering::Relaxed);
        cap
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

/// Whether the Lua heap of `lua` is full ([`LuaHeap::set_full`]): the
/// kernel draws the screen with no Lua.
pub(crate) fn full(lua: &Lua) -> bool {
    lua.app_data_ref::<Counts>().is_some_and(|counts| counts.0.is_full())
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

    /// The cap of [`capped_lua`]: its reserve is a quarter of it, 4 MiB.
    const CAP: u64 = 16 << 20;

    /// A state with the allocator, its counts, and a cap of [`CAP`].
    fn capped_lua() -> (Lua, Arc<LuaHeap>) {
        let (lua, heap) = counted_lua();
        assert!(heap.in_use() < CAP / 2, "the state starts small");
        heap.set_cap(Some(CAP));
        (lua, heap)
    }

    #[test]
    fn the_reserve_ends_a_quarter_of_a_small_cap_over_the_heap_at_the_first_stop_whatever_the_later_stops() {
        let (lua, heap) = capped_lua();
        keep(&lua, 17);
        assert_eq!(heap.stop(), Some(CAP), "the stop gives the cap for the message");
        lua.load("more = string.rep('y', 1024 * 1024)").exec().unwrap();
        assert_eq!(heap.stop(), None, "1 MiB more is in the reserve");
        lua.load("most = string.rep('z', 8 * 1024 * 1024)").exec().unwrap();
        assert_eq!(heap.stop(), Some(CAP), "past the reserve, the hook stops again");
        lua.load("last = string.rep('w', 1024 * 1024)").exec().unwrap();
        assert_eq!(heap.stop(), Some(CAP), "a second stop gives no more room");
    }

    #[test]
    fn a_heap_under_its_cap_releases_the_reserve_and_is_not_full() {
        let (lua, heap) = capped_lua();
        keep(&lua, 17);
        assert_eq!(heap.set_full(), (CAP, true), "the heap gets full once");
        assert_eq!(heap.set_full(), (CAP, false), "and stays full");
        lua.load("keep = nil").exec().unwrap();
        for _ in 0..3 {
            lua.gc_collect().unwrap();
        }
        assert!(!heap.over_or_release(), "the heap is under its cap again");
        assert!(!heap.is_full(), "and not full");
        keep(&lua, 17);
        assert_eq!(heap.stop(), Some(CAP), "past the cap, a callback stops again: the reserve is gone");
    }

    #[test]
    fn a_state_with_the_allocator_of_paw_takes_no_second_one() {
        let (lua, _) = counted_lua();
        let Err(error) = install(&lua) else { panic!("a second allocator went on the state") };
        assert!(matches!(error, mlua::Error::MemoryControlNotAvailable), "{error:?}");
    }
}
