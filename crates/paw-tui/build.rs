//! Exports the allocation functions of the module `zeroed_heap` from the
//! program `paw`, so that the plugins that it loads use them.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let target = |key: &str| std::env::var(key).unwrap_or_default();
    let glibc = target("CARGO_CFG_TARGET_OS") == "linux" && target("CARGO_CFG_TARGET_ENV") == "gnu";
    if glibc && target("CARGO_CFG_TARGET_VENDOR") != "browserpod" {
        for function in ["malloc", "aligned_alloc", "posix_memalign"] {
            println!("cargo:rustc-link-arg-bins=-Wl,--export-dynamic-symbol={function}");
        }
    }
}
