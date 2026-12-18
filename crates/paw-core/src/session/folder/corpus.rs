//! The songs of the mix of the render gate, read from their folders: the
//! project graph that each composes is its golden snapshot.

use crate::model::project_graph::compose;
use crate::model::project_graph::fixtures::graph_text;

/// The folders of the songs of the mix of the render gate
/// (`tests/render-gate/folders`).
fn corpus_folders() -> Vec<std::path::PathBuf> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/render-gate/folders");
    let mut folders: Vec<_> = std::fs::read_dir(&root)
        .expect("the folders of the corpus")
        .map(|entry| entry.expect("a folder of the corpus").path())
        .collect();
    folders.sort();
    folders
}

#[test]
fn each_song_of_the_corpus_composes_the_graph_of_its_snapshot() {
    let folders = corpus_folders();
    assert_eq!(folders.len(), 11, "the songs of the mix of the render gate");
    for folder in folders {
        let song = folder.file_name().and_then(|n| n.to_str()).expect("a song name").to_owned();
        let read = super::read(&super::Home::default(), &folder)
            .unwrap_or_else(|e| panic!("{song} reads: {e:#}"));
        assert_eq!(read.project.validate_mix(&[]).map_err(|e| e.to_string()), Ok(()), "{song}: the mix obeys its rules");
        let graph = compose(&read.project, None);
        insta::assert_snapshot!(format!("corpus_{song}"), graph_text(&graph));
    }
}
