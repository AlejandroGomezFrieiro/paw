#!/bin/sh
# Makes the files of tools/apidoc.lua that git does not keep, the API
# reference (docs/reference/api.md) and the LuaLS meta file
# (runtime/meta/paw.lua), when their sources changed since paw made them.
#
#   tools/apidoc.sh             builds paw first when the checkout has none
#   tools/apidoc.sh --if-built  does nothing when no paw of this checkout is built
#   tools/apidoc.sh regen       writes the kept files (the declarations of runtime/types too)
#                               with the runtime as it is in the tree, not the built one:
#                               use it when a stale declaration stops the build of the runtime
#
# The dev shell runs it with --if-built, so that entering it never builds
# and says nothing.
ROOT=$(cd "$(dirname "$0")/.." && pwd)
if [ "${1:-}" = regen ]; then
  cd "$ROOT" || exit 1
  PAW_RUNTIME=$ROOT/runtime exec tests/tools/run.sh --clean --no-plugins -l tools/apidoc.lua
fi
. "$ROOT/tests/tools/env.sh"
if [ "${1:-}" = --if-built ]; then
  paw_found "$("$ROOT/tools/stamp.sh" "$ROOT" | sed -n 's/^rust //p')" || exit 0
  paw_ready > /dev/null 2>&1
  exit 0
fi
paw_ready
