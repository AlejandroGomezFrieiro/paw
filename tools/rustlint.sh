#!/bin/sh
# The checks of the Rust code that clippy does not do, cheap enough for each
# commit (.githooks/pre-commit) and part of `nix flake check` (check
# `rustlint`). The rules are ast-grep rules in tools/ast-grep/rules, each
# with examples in tools/ast-grep/tests:
#
# - constant-fn: no free function that gives a constant, such as a serde
#   default `fn one() -> f64 { 1.0 }`. A type with `Default` says the default.
# - serde-default-fn: no `#[serde(default = "name")]`.
# - one-value-helper: no free `is_zero`, `is_one`, `is_false` or `is_true`
#   helper. paw-core's `model::serde_util::is_default` does the job.
# - deny-warnings: no `#![deny(warnings)]` in the source. A new compiler adds
#   lints and the build breaks. `cargo clippy -- -D warnings` does the job.
# - model-names-higher-layer: no module of paw-core's model names a module
#   of paw-core outside the model.
# - model-side-names-higher-layer: paw-core's history, edits, attr_map,
#   clipfile and events name no module of paw-core but the model and each
#   other, and do not name paw_engine.
# - document-names-model-side: paw-core's document (document.rs and
#   document/) names no module of paw-core but the model, history, edits,
#   attr_map, clipfile, events and itself, and does not name paw_engine.
# - audio-no-log: no log macro in paw-engine. Its code runs on the audio
#   thread: the engine counts, and the kernel logs the counts.
# - session-field-group: each field of paw-core's Session is a group of
#   state, with a type that names the module of its subsystem.
# - session-module-state: a module that owns the state of a subsystem of
#   the session (each file under session/files_watch/, recording/, media/,
#   render/, stretching/, readback/, watch/, clip_jobs/, freezing/,
#   midi_in/ and audition/) does not name Session.
# - test-in-blocks: no `#[test]` function with three or more bare blocks
#   `{ ... }` in its body: those are old tests put in sequence to lower the
#   count of tests. Delete each body whose rule another test guards, make it
#   a row of a table, or keep it as a test of its own.
#
# It also tests the comment rules of tools/ast-grep/comments, which
# tools/comment-hook.py runs on each edit of an agent, and scans the rule
# of tools/ast-grep/writes:
#
# - own-writes: no `std::fs::write`, `fs::rename`, `File::create`,
#   `fs::remove_file`, `fs::copy` or `safe::write_file` in paw-core
#   outside OwnWrites (session/files_watch/own.rs), fs_api.rs, safe.rs and
#   the tests. A write there claims its path, so that paw does not ask
#   about its own file as a change from outside. The files that write only
#   outside a project folder are in tools/ast-grep/writes/allowed.txt, each
#   with its reason.
#
# The lints of clippy (casts, unwrap, long functions) are in
# [workspace.lints.clippy] of Cargo.toml, and `cargo clippy -- -D warnings`
# checks them.
#
#   tools/rustlint.sh        check, and print each place at fault
cd "$(dirname "$0")/.." || exit 1
if ! command -v ast-grep > /dev/null; then
  echo "rustlint: no ast-grep outside the dev shell; the Rust pattern rules did not run" >&2
  exit 0
fi
ast-grep test --skip-snapshot-tests > /dev/null || exec ast-grep test --skip-snapshot-tests
comments=tools/ast-grep/comments/sgconfig.yml
ast-grep test -c "$comments" --skip-snapshot-tests > /dev/null || exec ast-grep test -c "$comments" --skip-snapshot-tests
writes=tools/ast-grep/writes/sgconfig.yml
ast-grep test -c "$writes" --skip-snapshot-tests > /dev/null || exec ast-grep test -c "$writes" --skip-snapshot-tests
set --
while read -r file reason; do
  case "$file" in '' | '#'*) continue ;; esac
  if [ -z "$reason" ]; then
    echo "rustlint: $file in tools/ast-grep/writes/allowed.txt has no reason" >&2
    exit 1
  fi
  set -- "$@" --globs "!$file"
done < tools/ast-grep/writes/allowed.txt
ast-grep scan -c "$writes" "$@" crates/paw-core/src || exit 1
ast-grep scan crates extensions tests/harness
