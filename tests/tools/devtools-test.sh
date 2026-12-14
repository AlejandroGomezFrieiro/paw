#!/bin/sh
# Tests the dev shell's cargo (tools/bin/cargo), with and without the queue
# of heavy, and the no-comments hook
# (tools/comment-hook.py) with a stand-in cargo in a scratch folder, and the
# guard hook (tools/guard-hook.py) on tests/tools/guard-cases.txt, and the
# runtime folder that tests/tools/env.sh makes and removes. The flake's
# check `devtools` runs it with heavy; it needs git and python3, and tests
# the queue only when heavy is on PATH.
#
#   tests/tools/devtools-test.sh
set -u
here=$(cd "$(dirname "$0")/../.." && pwd)
work=$(mktemp -d) || exit 1
trap 'chmod -R u+w "$work"; rm -rf "$work"' EXIT
failed=0
check() {
  if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1: got '$2', want '$3'"; failed=1; fi
}

deep=$work/a-deep-temporary-folder-like-the-scratchpad-of-an-agent-sandbox/session
mkdir -p "$deep" "$work/env"
printf '. "$HERE/tests/tools/env.sh"\n%s\n' 'echo "$XDG_RUNTIME_DIR"' > "$work/env/print.sh"
printf '. "$HERE/tests/tools/env.sh"\n%s\n' 'echo "$XDG_RUNTIME_DIR"; exec true' > "$work/env/exec.sh"
printf '. "$HERE/tests/tools/env.sh"\ntrap "" EXIT\n%s\n' 'echo "$XDG_RUNTIME_DIR"' > "$work/env/trap.sh"
printf '. "$HERE/tests/tools/env.sh"\n%s\n' 'echo "$XDG_RUNTIME_DIR"; sh "$WORK/env/print.sh"' > "$work/env/nested.sh"
printf '. "$HERE/tests/tools/env.sh"\n%s\n' 'echo "$XDG_RUNTIME_DIR" > "$WORK/env/up"; read x < "$WORK/env/hold"' > "$work/env/hold.sh"
env_run() {
  TMPDIR=$deep HERE=$here WORK=$work ROOT=$here PAW_TEST_SCRATCH=$work/env/scratch sh "$work/env/$1"
}
gone() {
  n=0
  while [ -e "$1" ] && [ "$n" -lt 100 ]; do sleep 0.1; n=$((n + 1)); done
  if [ -e "$1" ]; then echo kept; else echo gone; fi
}
dir=$(env_run print.sh)
check "a run makes its runtime folder in TMPDIR" "$(dirname "$dir")" "$deep"
check "the runtime folder is gone the moment the run ends" "$([ -e "$dir" ] && echo kept || echo gone)" gone
extra=$((${#dir} - ${#deep} + 9))
check "the control socket adds at most 28 bytes to TMPDIR, so an 80 byte TMPDIR fits in 108" "$([ "$extra" -le 28 ] && echo fits || echo "$extra")" fits
dir=$(env_run exec.sh)
check "the runtime folder is removed when the script ends with exec" "$(gone "$dir")" gone
dir=$(env_run trap.sh)
check "the runtime folder is removed when the script sets its own trap" "$(gone "$dir")" gone
check "a script of the run uses the runtime folder of the run" "$(env_run nested.sh | uniq | wc -l)" 1

mkfifo "$work/env/hold" "$work/env/up"
env_run hold.sh &
read -r first < "$work/env/up"
second=$(env_run print.sh)
check "two runs have their own runtime folders" "$([ "$first" != "$second" ] && echo own || echo shared)" own
check "a run that ends leaves the folder of a run beside it" "$(gone "$second")$([ -d "$first" ] && echo kept)" gonekept
echo > "$work/env/hold"
wait
check "the run beside it removes its folder when it ends" "$(gone "$first")" gone

mkdir -p "$work/fake" "$work/repo/tools/bin" "$work/other"
cat > "$work/fake/cargo" << 'EOF'
#!/bin/sh
echo "jobs=$CARGO_BUILD_JOBS args=$*"
[ "$1" = build ] && mkdir -p target/debug && touch target/debug/paw
exit 0
EOF
chmod +x "$work/fake/cargo"
cp "$here/tools/bin/cargo" "$work/repo/tools/bin/cargo"
cp "$here/tools/queue-defaults.sh" "$here/tools/stamp.sh" "$work/repo/tools/"
(cd "$work/repo" && git init -q && touch Cargo.toml && git add . && git -c user.name=t -c user.email=t@t commit -qm init)
(cd "$work/other" && git init -q)
export PAW_CARGO=$work/fake/cargo PAW_CARGO_LOCKS=$work/locks PAW_CARGO_SLOTS=1 PAW_CARGO_WAIT=0
unset CI HEAVY_HELD CARGO_BUILD_JOBS CARGO_TARGET_DIR
cd "$work/repo" || exit 1
cargo=$work/repo/tools/bin/cargo
cores=$(nproc)

check "without heavy, a build runs at once with cargo's own jobs" "$(PAW_HEAVY=no-heavy-here "$cargo" check)" "jobs= args=check"
PAW_HEAVY=no-heavy-here "$cargo" build > /dev/null
check "without heavy, a build of paw writes its stamp" "$(cat target/debug/paw.stamp)" "$(tools/stamp.sh)"
rm target/debug/paw.stamp
CARGO_TARGET_DIR=$work/other/target "$cargo" check > /dev/null 2>&1
check "a target of another checkout is refused" "$?" 2

if command -v heavy > /dev/null; then
  check "a light command runs at once" "$("$cargo" metadata)" "jobs= args=metadata"
  check "a build gets the cores of its slot" "$("$cargo" check)" "jobs=$cores args=check"
  "$cargo" build > /dev/null
  check "a build of paw in the queue writes its stamp" "$(cat target/debug/paw.stamp)" "$(tools/stamp.sh)"
  mkfifo "$work/ready" "$work/gate"
  heavy --pool cargo --slots 1 --dir "$work/locks" -- sh -c "echo > '$work/ready'; read x < '$work/gate'" &
  read -r _ < "$work/ready"
  "$cargo" check > /dev/null 2>&1
  check "a build waits while the slot is held (timeout 0)" "$?" 75
  check "a cargo inside a held slot runs at once" "$(HEAVY_HELD=cargo "$cargo" check)" "jobs= args=check"
  echo > "$work/gate"
  wait
else
  echo "skip the queue: heavy is not on PATH"
fi

mkdir -p crates/paw-mcp/src
echo '{}' > crates/paw-mcp/src/api_schema.json
echo 'fn a() {}' > crates/paw-mcp/src/lib.rs
git add crates > /dev/null
rust_line() { tools/stamp.sh | sed -n 's/^rust //p'; }
before=$(rust_line)
echo '{"a":1}' > crates/paw-mcp/src/api_schema.json
check "a new generated MCP schema leaves the rust hash as it was" "$(rust_line)" "$before"
echo 'fn b() {}' > crates/paw-mcp/src/lib.rs
check "a changed Rust file changes the rust hash" "$([ "$(rust_line)" != "$before" ] && echo changed)" changed

cp -r "$here/tools/ast-grep" tools/
printf '// Make a.\nfn f() {\n    let a = 1; // one\n}\n' > a.rs
patch='[{"newStart":1,"lines":["+// Make a.","+fn f() {","     let a = 1; // one"," }"]}]'
hook_input='{"tool_input":{"file_path":"'"$work"'/repo/a.rs"},"tool_response":{"structuredPatch":'"$patch"'}}'
out=$(echo "$hook_input" | python3 -I "$here/tools/comment-hook.py" 2>&1)
check "the hook reports a comment that the edit added" "$(echo "$out" | grep -c '^  L')" 1
check "the hook names its line" "$(echo "$out" | grep '^  L' | cut -c1-6)" "  L1: "
while IFS='	' read -r want command; do
  input=$(printf '%s' "$command" | python3 -c 'import json, sys; print(json.dumps({"tool_input": {"command": sys.stdin.read()}}))')
  printf '%s' "$input" | python3 -I "$here/tools/guard-hook.py" > /dev/null 2>&1
  check "guard: $command" "$?" "$want"
done < "$here/tests/tools/guard-cases.txt"

lock_scratch=$work/lock-scratch
mkdir -p "$lock_scratch"
echo "pid 4242, started then" > "$lock_scratch/suite.running"
refusal=$(flock "$lock_scratch/suite.lock" env PAW_TEST_SCRATCH=$lock_scratch ROOT=$here sh "$here/tests/tools/suite.sh" only nothing 2>&1)
check "a second suite run in the same scratch folder is refused with status 2" "$?" 2
check "the refusal names the running one" "$(echo "$refusal" | grep -c 'pid 4242, started then')" 1
daemon=$work/daemon
mkdir -p "$daemon/root/tools/bin" "$daemon/scratch"
printf '#!/bin/sh\necho "rust daemon-test"\n' > "$daemon/root/tools/stamp.sh"
printf '#!/bin/sh\nsleep 300 > /dev/null 2>&1 &\necho $! > %s/pid\nexit 1\n' "$daemon" > "$daemon/root/tools/bin/cargo"
chmod +x "$daemon/root/tools/stamp.sh" "$daemon/root/tools/bin/cargo"
PAW_TEST_SCRATCH=$daemon/scratch ROOT=$daemon/root sh "$here/tests/tools/suite.sh" only nothing > /dev/null 2>&1
flock -n "$daemon/scratch/suite.lock" true
check "a daemon that the build of a suite run starts does not keep the lock" "$?" 0
kill "$(cat "$daemon/pid" 2> /dev/null)" 2> /dev/null
exit "$failed"
