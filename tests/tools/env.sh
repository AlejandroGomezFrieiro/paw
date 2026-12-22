# Sourced by the scripts beside it, and by bench/. Everything a test run
# writes goes under the checkout's own `target/test-scratch` (or
# $PAW_TEST_SCRATCH), never into the home directory, and the window is only
# ever shown on a private display. The language, the time zone and the
# display are the same on each machine (LANG, LC_ALL, TZ, and no DISPLAY),
# and so is the terminal of a test (TERM, COLORTERM, no NO_COLOR): the values
# of the terminal of the person do not reach a test. tests/tools/run.sh sets
# PAW_ENV_BY_HAND, and a paw that a person runs keeps their terminal.
# crates/paw-test-support/src/sealed.rs gives the Rust tests the same. A script outside tests/tools sets ROOT to the checkout first.
ROOT=${ROOT:-$(cd "$(dirname "$0")/../.." && pwd)}
SCRATCH=${PAW_TEST_SCRATCH:-$ROOT/target/test-scratch}
mkdir -p "$SCRATCH/xdg" "$SCRATCH/shots"
export XDG_CACHE_HOME=$SCRATCH/xdg/cache XDG_STATE_HOME=$SCRATCH/xdg/state
export XDG_CONFIG_HOME=$SCRATCH/xdg/config
# A test never finds the plugins of the machine: the plugin folders are an
# empty folder, and the home is a scratch one, so neither ~/.clap nor ~/.vst3
# is searched. A bundle in ~/.vst3 can be a yabridge bridge, which starts wine
# in the owner's prefix. `suite.sh plugins` gives its own known plugins in
# PAW_TEST_WITH_PLUGINS: folders that each hold clap/, vst3/ and lv2/.
# WINEPREFIX is a scratch one in case a bridge loads anyway.
# Cargo keeps its own home (the registry), which the stub build needs.
mkdir -p "$SCRATCH/home" "$SCRATCH/no-plugins"
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
export HOME=$SCRATCH/home
export CLAP_PATH=$SCRATCH/no-plugins VST3_PATH=$SCRATCH/no-plugins LV2_PATH=$SCRATCH/no-plugins
if [ -n "${PAW_TEST_WITH_PLUGINS:-}" ]; then
  CLAP_PATH=$(echo "$PAW_TEST_WITH_PLUGINS" | sed "s#:#/clap:#g")/clap
  VST3_PATH=$(echo "$PAW_TEST_WITH_PLUGINS" | sed "s#:#/vst3:#g")/vst3
  LV2_PATH=$(echo "$PAW_TEST_WITH_PLUGINS" | sed "s#:#/lv2:#g")/lv2
fi
export LADSPA_PATH=$SCRATCH/no-plugins DSSI_PATH=$SCRATCH/no-plugins VST3_PRESET_PATH=$SCRATCH/no-plugins
export WINEPREFIX=$SCRATCH/wine
# The user name is not the owner's, so that no test finds the owner's
# /etc/profiles/per-user folder. git reads no configuration of the system.
export USER=paw-test LOGNAME=paw-test GIT_CONFIG_NOSYSTEM=1
export LANG=C.UTF-8 LC_ALL=C.UTF-8 TZ=UTC
unset DISPLAY WAYLAND_DISPLAY XAUTHORITY
# A paw gives its programs the path of its socket: a test that runs from a
# terminal inside a paw does not talk to it.
unset PAW_SOCKET
if [ -z "${PAW_ENV_BY_HAND:-}" ]; then
  export TERM=xterm-256color COLORTERM=truecolor
  unset NO_COLOR
fi
# A paw that is not told where to listen opens its control socket in the
# runtime folder, where the owner's paw listens: the tests get their own.
# It is short, for a socket path must fit in 108 bytes. Each run makes a new
# one, and it goes when the run ends. A run holds the write end of a pipe
# (fd 9, which each child inherits). A small watcher waits for the end of
# the pipe, which comes when the last holder has ended, and then removes the
# folder. So the clean-up survives an `exec`, a script that sets its own
# trap, and a kill that the trap of this script does not see. The watcher
# closes the handles of its caller first, because the harness takes an open
# one for a process that the test left behind. The trap removes the folder at
# once when this script ends. A script that this run starts finds the folder
# in PAW_TEST_RUNTIME and uses it.
if [ -z "${PAW_TEST_RUNTIME:-}" ] || [ ! -d "$PAW_TEST_RUNTIME" ]; then
  PAW_TEST_RUNTIME=$(mktemp -d "${TMPDIR:-/tmp}/paw-run.XXXXXX") || exit 1
  chmod 700 "$PAW_TEST_RUNTIME"
  mkfifo "$PAW_TEST_RUNTIME/.holders"
  (
    for held in /proc/self/fd/*; do
      held=${held##*/}
      case $held in
        0 | 1 | 2 | *[!0-9]*) ;;
        *) eval "exec $held>&-" ;;
      esac
    done
    read -r _ < "$PAW_TEST_RUNTIME/.holders"
    rm -rf "$PAW_TEST_RUNTIME"
  ) > /dev/null 2>&1 &
  exec 9> "$PAW_TEST_RUNTIME/.holders"
  trap 'rm -rf "$PAW_TEST_RUNTIME"' EXIT
  trap 'exit 129' HUP
  trap 'exit 130' INT
  trap 'exit 143' TERM
  export PAW_TEST_RUNTIME
fi
export XDG_RUNTIME_DIR=$PAW_TEST_RUNTIME
# The data folder holds the trash, which a file reaches by a rename, so it must
# be on the disk of T.scratch (under TMPDIR). The runtime folder is there, and
# its path is short, as a socket path of a test must be. Each paw of a run
# gets a folder of its own, and it goes with the runtime folder.
export XDG_DATA_HOME=$PAW_TEST_RUNTIME/d$$
mkdir -p "$XDG_DATA_HOME"
# tests/suite.lua refuses to run without this: only these scripts (and
# the sealed::seal helper of the Rust tests) give the environment above.
export PAW_TEST_ENV=1
# The window asks the desktop for its file dialogs over the session bus:
# a test must never reach the real desktop's, where a dialog would open
# in front of the person at the machine.
# Only tests/tools/live.sh keeps the bus, for the keyring, in a run that
# opens no window.
export DBUS_SESSION_BUS_ADDRESS="${PAW_TEST_BUS:-unix:path=/nonexistent/bus}"
# Checkouts tested side by side each need a display number of their own.
PAW_TEST_DISPLAY=${PAW_TEST_DISPLAY:-96}
export PATH="$ROOT/tools/bin:$PATH" PAW_ROOT="$ROOT"
case "${PAW_TEST_PROFILE:-dev}" in
  dev) PROFILE_DIR=debug ;;
  release) PROFILE_DIR=release ;;
  *)
    echo "env.sh: PAW_TEST_PROFILE is dev or release, not $PAW_TEST_PROFILE" >&2
    exit 2
    ;;
esac
BIN=${PAW_TEST_BIN:-$ROOT/target/$PROFILE_DIR}
export PAW_TEST_STUB=${PAW_TEST_STUB:-$BIN/examples/libstub_clap.so}

paw_ready() {
  if [ -n "$PAW_TEST_IN_SUITE" ]; then
    lang_built
    return
  fi
  if [ "$PAW_TEST_STAMP" = off ]; then return 0; fi
  want=$("$ROOT/tools/stamp.sh" "$ROOT") || return 1
  want_rust=$(echo "$want" | sed -n 's/^rust //p')
  rust_of() { sed -n 's/^rust //p' "$1/paw.stamp" 2> /dev/null; }
  if [ -n "$PAW_TEST_BIN" ]; then
    if [ "$(rust_of "$BIN")" != "$want_rust" ]; then
      echo "env.sh: $BIN/paw was not built from the Rust sources of $ROOT (paw.stamp)." >&2
      echo "Unset PAW_TEST_BIN, and the tests build this checkout, or build that binary again." >&2
      return 1
    fi
  else
    paw_found "$want_rust"
    if [ -z "$BIN" ]; then
      BIN=$ROOT/target/$PROFILE_DIR
      echo "env.sh: building paw (${PAW_TEST_PROFILE:-dev} profile) in $ROOT" >&2
      (cd "$ROOT" && cargo build -q --profile "${PAW_TEST_PROFILE:-dev}" -p paw-tui -p paw-mcp -p chain-lsp &&
        cargo build -q --profile "${PAW_TEST_PROFILE:-dev}" -p paw-plugins --example stub_clap --example stub_vst3) || return 1
      echo "$want" > "$BIN/paw.stamp"
    fi
  fi
  export PAW_TEST_BIN=$BIN PAW_TEST_STUB=$BIN/examples/libstub_clap.so
  have_runtime=$(sed -n 's/^runtime //p' "$BIN/paw.stamp" 2> /dev/null)
  want_runtime=$(echo "$want" | sed -n 's/^runtime //p')
  if [ -z "$PAW_RUNTIME" ] && [ "$have_runtime" != "$want_runtime" ]; then
    runtime=$ROOT/target/dev-runtime
    if [ "$(cat "$runtime/stamp" 2> /dev/null)" != "$want_runtime" ]; then
      echo "env.sh: making the runtime of $ROOT (tools/dev-runtime.sh)" >&2
      "$ROOT/tools/dev-runtime.sh" "$runtime" > /dev/null || return 1
      echo "$want_runtime" > "$runtime/stamp"
    fi
    export PAW_RUNTIME=$runtime
  fi
  api_products "$want" || return 1
  help_index "$want" || return 1
  lang_built || return 1
}

# The Lua of the Teal files that paw ships (tools/lang-build.lua). A paw of
# the tests loads it from PAW_LANG_BUILT, so no test loads the Teal compiler
# for a shipped file. Each part of the suite runs this too (run.sh), so a
# runner that does not call paw_ready first (nextest alone) gets it. The
# folder is target/lang-built/<key>, where the key is the hash of the
# shipped `.tl` files, of the compiler and of paw/lang.tl and paw/lang/tool.tl: the Lua depends
# on nothing more. A folder is made under another name and renamed when it
# is complete, so parts that start together never read half of one, and the
# first rename wins. The folders of other keys go.
lang_built() {
  key=$(cd "$ROOT" && git ls-files -co --exclude-standard -- 'extensions/*.tl' 'config/*.tl' runtime/lua/tl.lua runtime/lua/paw/lang.tl runtime/lua/paw/lang/tool.tl |
    while read -r file; do [ -f "$file" ] && echo "$file"; done | git hash-object --stdin-paths | sha256sum | cut -c1-16) || return 1
  built=$ROOT/target/lang-built/$key
  if [ ! -d "$built" ]; then
    part=$ROOT/target/lang-built/.part.$$
    mkdir -p "$ROOT/target/lang-built"
    if ! (cd "$ROOT" && "$BIN/paw" --clean --no-plugins -l tools/lang-build.lua "$part" > "$part.out" 2>&1); then
      cat "$part.out" >&2
      rm -rf "$part" "$part.out"
      echo "env.sh: tools/lang-build.lua failed" >&2
      return 1
    fi
    mv -T "$part" "$built" 2> /dev/null || rm -rf "$part"
    rm -f "$part.out"
    for old in "$ROOT"/target/lang-built/*; do
      [ "$old" = "$built" ] || rm -rf "$old"
    done
  fi
  export PAW_LANG_BUILT=$built
}

# The outlines of the help pages that the dev build ships, which git does not
# keep: runtime/help-index.json (tools/help-index.lua). paw makes the file
# again when the stamp of the sources ($1) or a Markdown page changes. A page
# that changed since the file was made is scanned when help is first asked
# for, so an old file makes help slower, not wrong. paw writes a file of its
# own and moves it in place, so a run at the same time never reads half a file.
help_index() {
  pages=$(cd "$ROOT" && git ls-files -co --exclude-standard -- docs extensions | grep '\.md$' |
    while read -r page; do [ -f "$page" ] && echo "$page"; done | git hash-object --stdin-paths | sha256sum | cut -c1-16)
  stamp=$ROOT/target/help-index.stamp
  key=$(printf '%s\npages %s\n' "$1" "$pages")
  if [ "$(cat "$stamp" 2> /dev/null)" = "$key" ] && [ -f "$ROOT/runtime/help-index.json" ]; then
    return 0
  fi
  rm -f "$stamp"
  mkdir -p "$ROOT/target"
  part=$ROOT/target/help-index.$$.json
  if ! (cd "$ROOT" && "$BIN/paw" --clean --no-plugins -l tools/help-index.lua "$part" > "$ROOT/target/help-index.out" 2>&1); then
    cat "$ROOT/target/help-index.out" >&2
    rm -f "$part"
    echo "env.sh: tools/help-index.lua failed" >&2
    return 1
  fi
  mv -f "$part" "$ROOT/runtime/help-index.json"
  echo "$key" > "$stamp"
}

# BIN is the folder of a paw built from the Rust sources whose hash is $1:
# this checkout's, else the main checkout's. Else BIN is empty.
paw_found() {
  main=$(git -C "$ROOT" rev-parse --path-format=absolute --git-common-dir 2> /dev/null)
  main=${main%/.git}
  BIN=
  for dir in "$ROOT/target/$PROFILE_DIR" "$main/target/$PROFILE_DIR"; do
    if [ "$(sed -n 's/^rust //p' "$dir/paw.stamp" 2> /dev/null)" = "$1" ] && [ -f "$dir/examples/libstub_clap.so" ] && [ -f "$dir/examples/libstub_vst3.so" ]; then
      BIN=$dir
      return 0
    fi
  done
  return 1
}

# The files of tools/apidoc.lua that no build reads and git does not keep:
# docs/reference/api.md and runtime/meta/paw.lua. paw makes them again when
# the stamp of the sources ($1, tools/stamp.sh) changes. The old files go
# first, so that a failure leaves no stale file for a test to read.
api_products() {
  stamp=$ROOT/target/apidoc.stamp
  if [ "$(cat "$stamp" 2> /dev/null)" = "$1" ] && [ -f "$ROOT/docs/reference/api.md" ] && [ -f "$ROOT/runtime/meta/paw.lua" ]; then
    return 0
  fi
  echo "env.sh: making the API reference and the LuaLS types (tools/apidoc.lua products)" >&2
  rm -f "$stamp" "$ROOT/docs/reference/api.md" "$ROOT/runtime/meta/paw.lua"
  mkdir -p "$ROOT/target"
  if ! (cd "$ROOT" && "$BIN/paw" --clean --no-plugins -l tools/apidoc.lua products > "$ROOT/target/apidoc.out" 2>&1); then
    cat "$ROOT/target/apidoc.out" >&2
    echo "env.sh: tools/apidoc.lua products failed" >&2
    return 1
  fi
  echo "$1" > "$stamp"
}
