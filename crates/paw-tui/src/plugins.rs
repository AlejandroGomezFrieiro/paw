//! Plugins and the helper processes that hold them (paw-plugins), and the
//! registry of devices with them. A BrowserPod pod has no plugins: there
//! the registry has the built-in devices only (web/browserpod/README.md).

use paw_engine::Registry;

use crate::args;

/// The registry of devices, with the plugin scan. Returns the scan's notes
/// and how many of them come from the scan itself. With `on_screen`, a line
/// on the terminal names each file that the scan looks into, while it
/// looks.
#[cfg(not(target_vendor = "browserpod"))]
pub(crate) fn registry(
    args: &args::Run,
    display_note: Option<String>,
    on_screen: bool,
) -> (Registry, Vec<String>, usize) {
    let mut registry = Registry::with_builtins();
    // Devices written in Lua always run in helpers: Lua must not run on
    // the audio thread.
    if let Ok(exe) = std::env::current_exe() {
        paw_luadev::set_helper(exe, paw_plugins::sandbox::remote);
    }
    // The folders to search are resolved once, here at the start, from
    // this program's environment. The scan, the rescans and the folders
    // that extensions add share the one value.
    let dirs = std::rc::Rc::new(std::cell::RefCell::new(paw_plugins::PluginDirs::from_env(
        |name| std::env::var_os(name),
    )));
    // Directories an extension adds are looked in even without the
    // plugins installed on the machine.
    let cache = crate::host::cache_dir().join("plugins.json");
    registry.set_add_dir(std::rc::Rc::new({
        let (cache, dirs) = (cache.clone(), dirs.clone());
        move |registry, dir| {
            paw_plugins::add_dir(registry, Some(&cache), &mut dirs.borrow_mut(), dir)
        }
    }));
    registry.set_remove_dir(std::rc::Rc::new({
        let dirs = dirs.clone();
        move |dir| dirs.borrow_mut().remove(dir)
    }));
    registry.set_plugin_dirs(std::rc::Rc::new({
        let dirs = dirs.clone();
        move || dirs.borrow().by_format()
    }));
    registry.set_attach(std::rc::Rc::new(paw_plugins::attach::add));
    let mut plugin_notes = if args.no_plugins {
        Vec::new()
    } else {
        // Each plugin gets a process of its own, started from this program.
        if !args.plugins_in_process
            && let Ok(exe) = std::env::current_exe()
        {
            paw_plugins::sandbox::set_host_command(
                vec![exe.to_string_lossy().into_owned(), "plugin-host".into()],
                Some(&cache),
            );
        }
        let progress = ScanLine::new(on_screen);
        let notes = paw_plugins::register(&mut registry, Some(&cache), &dirs.borrow(), progress.teller());
        progress.clear();
        paw_plugins::sandbox::wrap(&mut registry, &dirs.borrow());
        registry.set_rescan(std::rc::Rc::new(move |registry, name| {
            paw_plugins::rescan(registry, Some(&cache), name, &dirs.borrow())
        }));
        notes
    };
    // What the scan said, apart from the note about the display.
    let scanned = plugin_notes.len();
    plugin_notes.extend(display_note);
    (registry, plugin_notes, scanned)
}

/// The line on the terminal that names the file that the plugin scan looks
/// into: a scan that loads many plugins can take a minute, and what the
/// plugins print goes to the log.
#[cfg(not(target_vendor = "browserpod"))]
struct ScanLine {
    on_screen: bool,
    shown: std::rc::Rc<std::cell::Cell<bool>>,
}

#[cfg(not(target_vendor = "browserpod"))]
impl ScanLine {
    fn new(on_screen: bool) -> Self {
        Self { on_screen, shown: std::rc::Rc::default() }
    }

    /// What the scan tells each file it looks into.
    fn teller(&self) -> impl FnMut(&std::path::Path) + 'static {
        let (on_screen, shown) = (self.on_screen, self.shown.clone());
        move |path| {
            if on_screen {
                let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
                let line = format!("\r\x1b[Kpaw: reading the plugin files, which takes a while the first time: {name}");
                shown.set(std::io::Write::write_all(&mut crate::stdio::Screen, line.as_bytes()).is_ok());
            }
        }
    }

    /// Take the line off the terminal, if the scan showed it.
    fn clear(&self) {
        if self.shown.get() {
            let _ = std::io::Write::write_all(&mut crate::stdio::Screen, b"\r\x1b[K");
        }
    }
}

/// In a pod: the built-in devices only, and no notes.
#[cfg(target_vendor = "browserpod")]
pub fn registry(_args: &args::Run, display_note: Option<String>, _on_screen: bool) -> (Registry, Vec<String>, usize) {
    (
        Registry::with_builtins(),
        display_note.into_iter().collect(),
        0,
    )
}

/// A terminal older than the display it names cannot open a plugin's
/// window: put that right. Returns a note for the user, if any.
///
/// # Safety
///
/// It changes the environment: call it while no other thread runs.
pub(crate) unsafe fn repair_display_env() -> Option<String> {
    #[cfg(not(target_vendor = "browserpod"))]
    {
        let home = crate::host::home_dir();
        // SAFETY: The caller promises that no other thread runs.
        unsafe { paw_plugins::repair_display_env(home.as_deref()) }
    }
    #[cfg(target_vendor = "browserpod")]
    None
}

/// `paw plugin-host`: hold one plugin, or one Lua device, in this process.
/// Returns the exit code.
///
/// # Safety
///
/// Only the helper that a running paw started calls it: the socket and the
/// memory named in `args` are descriptors it inherited, and no thread has
/// started yet.
pub(crate) unsafe fn host(args: &[String]) -> i32 {
    #[cfg(not(target_vendor = "browserpod"))]
    {
        // A device written in Lua is held the way a plugin is.
        if args.first().is_some_and(|kind| kind.starts_with("lua:")) {
            // SAFETY: As the caller promises.
            return unsafe {
                paw_plugins::sandbox::serve_with(args, |_, rate, block| {
                    paw_luadev::serve_make(rate, block)
                })
            };
        }
        // The helper looks for the plugin where the program that started it
        // did: the same environment, and the folders that it added.
        let dirs = paw_plugins::PluginDirs::for_helper(|name| std::env::var_os(name));
        // SAFETY: As the caller promises.
        unsafe { paw_plugins::sandbox::serve(args, &dirs) }
    }
    #[cfg(target_vendor = "browserpod")]
    {
        let _ = args;
        tracing::error!("this build of paw holds no plugins");
        1
    }
}

/// `paw plugin-scan`: look into plugin files, or into Lua devices after
/// the word `lua`. Returns the exit code.
pub(crate) fn scan(args: &[String]) -> i32 {
    if let Some(("lua", rest)) = args.split_first().map(|(first, rest)| (first.as_str(), rest)) {
        return paw_luadev::scan_main(rest);
    }
    #[cfg(not(target_vendor = "browserpod"))]
    return paw_plugins::scan_main(
        args,
        &paw_plugins::PluginDirs::from_env(|name| std::env::var_os(name)),
    );
    #[cfg(target_vendor = "browserpod")]
    {
        let _ = args;
        tracing::error!("this build of paw holds no plugins");
        1
    }
}
