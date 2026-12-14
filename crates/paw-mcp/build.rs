//! Embeds every file of `crates/paw-core/src/api/` for the reference, so that
//! a new area needs no edit in this crate.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::{env, fs};

fn main() {
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets the manifest folder"));
    let api = manifest.join("../paw-core/src/api").canonicalize().expect("the api folder of paw-core");
    println!("cargo:rerun-if-changed={}", api.display());
    let mut names: Vec<String> = fs::read_dir(&api)
        .expect("the api folder is readable")
        .map(|entry| entry.expect("an entry of the api folder").file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".rs"))
        .collect();
    names.sort();
    let mut code = String::from("&[\n");
    for name in &names {
        writeln!(code, "    ({name:?}, include_str!({:?})),", api.join(name).display().to_string())
            .expect("a String takes a write");
    }
    code.push_str("]\n");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR")).join("api_files.rs");
    fs::write(out, code).expect("OUT_DIR is writable");
}
