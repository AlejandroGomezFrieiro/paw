//! The tests of [`DeviceRewrite`] over the steps of a document.

use std::sync::Arc;

use crate::document::{Document, PartOpts};
use crate::model::{DeviceInst, DeviceRewrite, Id, Part};

use paw_types::schedule::ScheduleTime;

fn device(id: Id) -> DeviceInst {
    DeviceInst {
        id,
        kind: "clap:test".into(),
        bypass: false,
        params: Default::default(),
        state: Some("a large state".into()),
        meta: Default::default(),
        loaded: 1,
        name: None,
        offline: false,
        sidechain: None,
        sidechain_pre: false,
        outputs: Default::default(),
        param_ids: Default::default(),
        files: Default::default(),
    }
}

/// A document with a device on part `a`, then steps that change part
/// `a` and part `b` in turn.
fn steps() -> (Document, Id) {
    let mut doc = Document::new(0.0);
    let a = doc.part_add(PartOpts::default()).unwrap();
    let b = doc.part_add(PartOpts::default()).unwrap();
    let id = doc.new_id();
    doc.edit(|p| {
        p.part_in(a)?.devices_mut()?.push(Arc::new(device(id)));
        Ok(())
    })
    .unwrap();
    doc.checkpoint(ScheduleTime::ZERO, 0.0);
    for step in 0..6 {
        let part = if step % 2 == 0 { a } else { b };
        doc.edit(|p| {
            p.part_in(part)?.name = format!("step {step}");
            Ok(())
        })
        .unwrap();
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
    }
    (doc, id)
}

/// The distinct versions of the part of device `id` in the steps.
fn part_versions(doc: &Document, id: Id) -> usize {
    let mut seen: Vec<*const Part> = doc
        .undo
        .history
        .states()
        .filter_map(|s| s.snapshot.find_device(id).map(|(part, _)| Arc::as_ptr(s.snapshot.part(part).unwrap())))
        .collect();
    seen.sort();
    seen.dedup();
    seen.len()
}

#[test]
fn the_steps_that_shared_a_device_share_its_one_new_version() {
    let (mut doc, id) = steps();
    let parts = part_versions(&doc, id);
    let mut calls = 0;
    let mut rewrite = DeviceRewrite::new(id, |d: &DeviceInst| {
        calls += 1;
        let mut d = d.clone();
        d.params.insert("Cutoff".into(), 0.42);
        Some(d)
    });
    doc.undo.history.change_snapshots(|p| rewrite.apply(p));
    drop(rewrite);
    assert_eq!(calls, 1, "one version of the device was there, so one new version");
    let devices: Vec<Arc<DeviceInst>> = doc
        .undo
        .history
        .states()
        .filter_map(|s| s.snapshot.find_device(id).map(|(part, at)| s.snapshot.part(part).unwrap().devices()[at].clone()))
        .collect();
    assert_eq!(devices.len(), 7, "the device is in each step after its add");
    assert!(devices.iter().all(|d| d.params.get("Cutoff") == Some(&0.42)), "each step has the value");
    assert!(devices.iter().all(|d| Arc::ptr_eq(d, &devices[0])), "and all share one device");
    assert_eq!(part_versions(&doc, id), parts, "the steps that shared a part share its new version");
}

#[test]
fn a_device_that_the_change_leaves_is_not_copied() {
    let (mut doc, id) = steps();
    let before = doc.undo.history.current_snapshot().clone();
    let mut rewrite = DeviceRewrite::new(id, |_: &DeviceInst| None);
    doc.undo.history.change_snapshots(|p| rewrite.apply(p));
    let after = doc.undo.history.current_snapshot();
    let (part, _) = after.find_device(id).unwrap();
    assert!(Arc::ptr_eq(after.part(part).unwrap(), before.part(part).unwrap()), "the part is the same");
}
