# Standards of code for review

The reviewer of a change reads this file, together with the diff and the
ticket. It holds the rules that need judgment. A rule that a tool can
check is a check, not a line here: the hook `.githooks/pre-commit`,
`tools/guard-hook.py`, clippy, the lints of `tools/` and `nix flake
check` hold those rules. The skills give the full rules. The list below
names what a review looks for first.

## Rust (skill `rust-skills`)

- A value has a type. A function that only gives a constant, a flag
  that selects a behavior, or a string that names a method is a smell.
  The fix is a type with `Default`, an `enum`, or a trait.
- A struct with many fields that change for different reasons is two or
  more structs. A function that does many steps in a row is a struct
  with methods, or a sequence of named steps.
- One helper has one home. A second copy of a helper (a dB conversion, a
  table of pitch names, a reader of bytes) is a defect. This is true
  even when the two copies agree today.
- The audio thread takes no lock, makes no allocation and does not wait.
  Look at each new call that a `process` function makes.
- A crate that `paw-crates.md` names does the job of hand-written code.
- A fix removes the class of the defect, not only the case that the
  report names. A range check after a cast that saturates keeps the
  cast: the fix is a checked conversion (`try_from`, `checked_*`) at the
  place where the value enters.

## Teal and Lua (skill `teal`)

- No `any` where a value has a shape.
- A module reads only the layers below it. A view does not read the
  private type of another view.
- A module of `runtime/lua/paw` that listens to model changes reads
  `kernel.changes`, not `clip.*` or `lane.*` by name. Extensions keep
  `paw.on(name)`.

## Tests (skills `lua-testing`, `rust-testing`, `prune-tests`)

- Each new test guards one behavior that a user or a caller relies on,
  and fails only when that behavior breaks.
- A fix of the user experience has a test that uses the real keys.
- A test waits for a state or an event. It does not check a time.
- The rule of the test has no other guard at the same level (the
  reviewer searches). Test a rule of the model, of a format or of an
  error text in Rust. Test a key, a command or a message in one Lua
  test with real keys.
- Three or more tests that differ only in data are one table, a property
  or a model key test. A row is data, not a copy of a body.
- A test has no old bodies in sequence. It has none as `do` blocks, none
  as a second fixture built inside it (`song()`, `T.start()`), and none
  as a name that joins rules with "and". The lints find only the blocks.
- A cut of tests lowers the lines of test code or the time, with the same
  rules guarded. A lower count alone is not a cut. Each deleted test names
  the test that guards its rule, and the report gives the count, the lines
  and the time before and after.
- The report names the mutation that made each new test fail. A test that
  passes without its fix is sent back.
- A test of a costly guard has a tier (`prune-tests`, `paw-code` part 7),
  and is not deleted. A test of the window alone has `tier = "window"`.

## Comments and text (skills `paw-code` part 5, `plain-writing`)

- Code has no comments, only doc comments (skill `no-comments`). A doc
  comment gives the contract or the reason, in STE, not what the name says.
- A user page, a README and an API doc comment follow `plain-writing`.
  The other text follows STE.
- A change of behavior changes each page that tells about it.

## Design (skill `architecture`)

- A change of a contract (a trait, a saved type, a file format, a
  `paw.*` function, a protocol message, a layer) has its ADR. The
  architecture documentation tells about it.
- A feature that not all users need is an extension. A change of the
  core for an extension is generic.

## The report

- Read the risks of the report as findings. A risk that a user meets in
  normal use is a bug: send it back. Examples are a wrong note, a key
  that goes to the wrong place, and a grid that is not the grid on the
  screen.
