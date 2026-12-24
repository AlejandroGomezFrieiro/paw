//! Exports the `operator new` of `paw-plugins` (its module `cpp_new`) from
//! the program `paw`, so that the C++ plugins that it loads use it.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let target = |key: &str| std::env::var(key).unwrap_or_default();
    if target("CARGO_CFG_TARGET_OS") == "linux" && target("CARGO_CFG_TARGET_VENDOR") != "browserpod" {
        println!("cargo:rustc-link-arg-bins=-Wl,--export-dynamic-symbol=_Znwm");
    }
}
