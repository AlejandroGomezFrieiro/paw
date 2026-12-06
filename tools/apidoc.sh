#!/bin/sh
# Makes the files of tools/apidoc.lua that git does not keep, the API
# reference (docs/reference/api.md) and the LuaLS meta file
# (runtime/meta/paw.lua), when their sources changed since paw made them.
#
#   tools/apidoc.sh             builds paw first when the checkout has none
#   tools/apidoc.sh --if-built  does nothing when no paw of this checkout is built
#   tools/apidoc.sh regen       writes the kept files: the declarations of runtime/types, the
#                               records of the schema, the kernel's events, the schema of paw-mcp
#                               and the lowered counts of any-allowed.txt. Use it after you add a
#                               schema type, a paw.api function or area, or a Teal module. It
#                               needs no hand edit of a generated file first.
#                               It builds paw only when no paw of the same Rust exists, and tries
#                               the strict build first. If that fails, it builds again with
#                               PAW_TEAL_STALE_DECLARATIONS set. With the variable set, a stale
#                               declaration is a warning and not an error. Then it compiles the
#                               runtime the same way and runs tools/apidoc.lua. At the end it
#                               compiles the runtime strictly and says how many type errors remain.
#                               The next build and `tools/apidoc.lua check` are strict.
#
# The dev shell runs it with --if-built, so that entering it never builds
# and says nothing.
ROOT=$(cd "$(dirname "$0")/.." && pwd)
if [ "${1:-}" = regen ]; then
  if [ -n "$PAW_TEST_UNDER_RUN" ]; then
    echo "apidoc.sh: regen does not start inside a paw that run.sh started" >&2
    exit 2
  fi
  . "$ROOT/tests/tools/env.sh"
  cd "$ROOT" || exit 1
  want=$("$ROOT/tools/stamp.sh" "$ROOT" | sed -n 's/^rust //p')
  if ! paw_found "$want"; then
    BIN=$ROOT/target/$PROFILE_DIR
    mkdir -p "$ROOT/target"
    build() { cargo build --profile "${PAW_TEST_PROFILE:-dev}" -p paw-tui -p paw-mcp -p chain-lsp; }
    if ! build > "$ROOT/target/regen-build.log" 2>&1; then
      tail -20 "$ROOT/target/regen-build.log" >&2
      echo "regen: the strict build failed, so a kept declaration is out of date; building with the switch" >&2
      PAW_TEAL_STALE_DECLARATIONS=1 build || exit 1
    fi
  fi
  runtime=$ROOT/target/regen-dev-runtime
  PAW_TEAL_STALE_DECLARATIONS=1 tools/dev-runtime.sh "$runtime" > /dev/null || exit 1
  PAW_TEAL_STALE_DECLARATIONS=1 PAW_RUNTIME=$runtime PAW_TEST_UNDER_RUN=1 "$BIN/paw" --clean --no-plugins -l tools/apidoc.lua || exit 1
  if tools/dev-runtime.sh "$ROOT/target/regen-dev-runtime-strict" > /dev/null; then
    echo "regen: no type error remains"
  else
    echo "regen: type errors remain; the strict build will refuse them" >&2
    exit 1
  fi
  exit 0
fi
. "$ROOT/tests/tools/env.sh"
if [ "${1:-}" = --if-built ]; then
  paw_found "$("$ROOT/tools/stamp.sh" "$ROOT" | sed -n 's/^rust //p')" || exit 0
  paw_ready > /dev/null 2>&1
  exit 0
fi
paw_ready
