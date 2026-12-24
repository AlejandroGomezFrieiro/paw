//! Property test of the routes between parts: what the edits made comes back
//! whole from the folder, the undo file and a safety copy.

use proptest::prelude::*;

use paw_engine::Registry;
use paw_engine::backend::BackendChoice;

use super::safety_copy::RecoveryNote;
use crate::document::route_edits::{edits, make, routes, start};
use crate::session::Session;

fn session() -> Session {
    Session::for_test(BackendChoice::Null, Registry::with_builtins())
}

/// An eighth of the cases of the other properties, and at most 256: each
/// case writes a song, its undo file and a safety copy to the disk.
fn config() -> ProptestConfig {
    let config = paw_test_support::proptest_config();
    ProptestConfig { cases: config.cases.div_ceil(8).min(256), ..config }
}

proptest! {
    #![proptest_config(config())]

    /// The parts are of the song or of a subproject. Each way to open gives
    /// each route, and no message: the last state from the folder and the
    /// copy, the one before it from the undo file.
    #[test]
    fn the_routes_that_edits_made_come_back_whole_with_no_message(edits in edits(), in_subproject in any::<bool>()) {
        let dir = tempfile::tempdir().expect("a folder");
        let [song, undo, copy] = ["song", "undo", "copy.json"].map(|name| dir.path().join(name));
        let mut made = session();
        start(&mut made.doc, in_subproject);
        for edit in &edits {
            prop_assert!(make(&mut made.doc, edit).is_ok());
        }
        made.project_save(Some(&song), Default::default()).expect("a save");
        made.undo_file_write(&undo, u64::MAX);
        made.undo_file_wait();
        made.project_backup(&copy, &RecoveryNote::default()).expect("a safety copy");
        let last = routes(&made.doc.project);

        let mut recovered = session();
        recovered.project_recover(&copy, None).expect("the copy opens");
        prop_assert_eq!(&recovered.doc.warnings, &Vec::<String>::new(), "the copy");
        prop_assert_eq!(&routes(&recovered.doc.project), &last, "the copy");

        let mut opened = session();
        opened.project_load(&song).expect("the song opens");
        prop_assert_eq!(&opened.doc.warnings, &Vec::<String>::new(), "the folder");
        prop_assert_eq!(&routes(&opened.doc.project), &last, "the folder");
        opened.undo_file_open(&undo).expect("the undo file");
        prop_assert_eq!(opened.undo(), made.undo(), "a state of the undo file: {:?}", &opened.doc.warnings);
        prop_assert_eq!(routes(&opened.doc.project), routes(&made.doc.project), "the undo file");
    }
}
