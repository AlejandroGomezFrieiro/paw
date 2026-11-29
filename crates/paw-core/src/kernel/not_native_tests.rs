//! A kernel built without the feature `native` has the functions of
//! `paw.api` for helper programs and sockets, and each of them says that
//! the build does not have them. `paw.api.build()` does not name them.

use mlua::Lua;

use super::Kernel;
use super::turn_tests::scratch_opts;
use crate::api;

#[test]
fn a_helper_program_or_a_socket_is_refused_with_a_message_that_names_it() {
    let home = tempfile::tempdir().unwrap();
    let kernel = Kernel::new(scratch_opts(&home)).unwrap();
    let lua = Lua::new();
    api::install(&lua, &kernel.shared).unwrap();
    let cases = [
        ("proc_spawn({ 'true' })", "helper programs are not in this build of paw"),
        ("sock_connect('paw.sock')", "sockets are not in this build of paw"),
    ];
    for (call, message) in cases {
        let error = lua.load(format!("require('paw.api').{call}")).exec().unwrap_err();
        assert!(error.to_string().contains(message), "{call}: {error}");
    }
    let features: Vec<String> = lua.load("return require('paw.api').build().features").eval().unwrap();
    assert!(
        !features.iter().any(|name| name == "processes" || name == "network"),
        "an extension that needs processes or the network is refused: {features:?}"
    );
}
