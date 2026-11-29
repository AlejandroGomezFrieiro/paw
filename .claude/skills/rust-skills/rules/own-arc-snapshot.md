# own-arc-snapshot

> Keep undo states as whole snapshots that share their unchanged parts through `Arc`, and change them with `Arc::make_mut`

## Why It Matters

There are two common ways to undo. The Command pattern stores each edit with its inverse, so that undo runs the inverse. Each new edit then needs a correct inverse, and one wrong inverse corrupts all the states after it. The Memento pattern stores the state before the edit. A plain deep copy of a large model for each edit costs too much memory and time.

Structural sharing fixes the cost. Put each large part of the model behind an `Arc`. Clone the root for a snapshot: that copies only the pointers. To edit, call `Arc::make_mut` on the path to the changed part. It copies a part only when another snapshot still shares it. A snapshot then costs about as much as the edit changed, undo is "go back to the old root", and no edit needs an inverse.

The sharing breaks without a sign. One `.clone()` of an inner value, one field outside an `Arc`, or one `Arc::new` that rebuilds an unchanged part makes each snapshot copy more. The tests still pass, but memory grows with each edit.

## Bad

```rust
// Command with an inverse: each edit must undo itself exactly.
trait Edit {
    fn apply(&self, project: &mut Project);
    fn revert(&self, project: &mut Project);
}

// Memento by deep copy: each snapshot copies every part and every clip.
#[derive(Clone)]
struct Project {
    parts: Vec<Part>,
}

fn snapshot(history: &mut Vec<Project>, project: &Project) {
    history.push(project.clone());
}
```

## Good

```rust
use std::sync::Arc;

#[derive(Clone)]
pub struct Project {
    pub parts: Vec<Arc<Part>>,
}

#[derive(Clone)]
pub struct Part {
    pub name: String,
    pub clips: Vec<Arc<Clip>>,
}

impl Project {
    /// Copies only the part that changes, and only if a snapshot shares it.
    pub fn rename(&mut self, index: usize, name: &str) {
        Arc::make_mut(&mut self.parts[index]).name = name.to_owned();
    }
}

fn edit(history: &mut Vec<Project>, project: &mut Project) {
    history.push(project.clone()); // copies the `Vec` of pointers only
    project.rename(0, "Bass");
}

#[test]
fn a_snapshot_shares_the_parts_that_the_edit_did_not_change() {
    let mut project = Project { parts: vec![part("Piano"), part("Drums")] };
    let before = project.clone();
    project.rename(0, "Bass");
    assert!(!Arc::ptr_eq(&before.parts[0], &project.parts[0]));
    assert!(Arc::ptr_eq(&before.parts[1], &project.parts[1]));
}
```

## In paw

- `crates/paw-core/src/history.rs` keeps the undo tree. Each state holds a whole `Project`. `crates/paw-core/src/model.rs` puts the tempo map, the master, each part, each nest, and inside a part its devices, chain, clips and lanes behind `Arc`, and edits them with `Arc::make_mut`.
- One user action is one state (AGENTS.md, philosophy 6). Make all the changes of one action on one working copy, then keep one snapshot.
- A new large field of the model goes behind an `Arc`. A small `Copy` field does not need one.
- Do not rebuild a part with `Arc::new(Part { .. })` when only one field changes. Use `Arc::make_mut` on the path to the field.
- Compare with `Arc::ptr_eq` to skip unchanged parts (`same_arcs` in `model.rs`). The sync uses this to send only what changed. A test of a new edit asserts that the parts it does not touch are still shared.
- A value that must not go back on undo (a cache, a meter, a live handle) stays outside the snapshot.

Source: <https://refactoring.guru/design-patterns/memento/rust/example>, <https://refactoring.guru/design-patterns/command/rust/example>, <https://doc.rust-lang.org/std/sync/struct.Arc.html#method.make_mut>

## See Also

- [own-arc-shared](own-arc-shared.md) - `Arc` for shared ownership
- [anti-clone-excessive](anti-clone-excessive.md) - a deep clone breaks the sharing
- [own-cow-conditional](own-cow-conditional.md) - the same copy-on-write idea for borrowed data
- [api-raii-guard](api-raii-guard.md) - the other kind of undo: a scope that puts a change back on exit
