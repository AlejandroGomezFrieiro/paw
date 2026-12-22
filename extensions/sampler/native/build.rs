//! Keeps the plugin in memory after a host closes it: a look for changed
//! files (`src/look.rs`) can still wait for a disk then.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rustc-cdylib-link-arg=-Wl,-z,nodelete");
}
