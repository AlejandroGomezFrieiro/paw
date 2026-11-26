# The machine's queue for cargo, sourced by tools/bin/cargo and tools/queue.sh.
# The folder is fixed, not $TMPDIR, so that every sandbox shares it.
PAW_CARGO_LOCKS=${PAW_CARGO_LOCKS:-/tmp/paw-suite-locks}
PAW_CARGO_SLOTS=${PAW_CARGO_SLOTS:-3}
paw_cores=$(nproc 2> /dev/null || echo 4)
PAW_CARGO_JOBS=$((paw_cores / PAW_CARGO_SLOTS))
[ "$PAW_CARGO_JOBS" -ge 1 ] || PAW_CARGO_JOBS=1
PAW_HEAVY=${PAW_HEAVY:-heavy}

paw_locks_shared() {
  [ -n "${PI_SANDBOXED:-}" ] || return 0
  command -v mountpoint > /dev/null || return 0
  mountpoint -q "$PAW_CARGO_LOCKS" && return 0
  echo "$1: $PAW_CARGO_LOCKS is private to this pi sandbox, so this run would not wait for the builds and tests of the other agents." >&2
  echo "Bind it into the sandbox (bwrap --bind $PAW_CARGO_LOCKS $PAW_CARGO_LOCKS) and start pi again." >&2
  return 1
}
