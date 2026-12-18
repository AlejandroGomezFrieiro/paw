#!/bin/sh
# Run the Lua suite with a binary and stub from the same build in CI.
#
#   sh tools/ci-lua.sh dev -j 2 --shuffle 7    the run of CI on each push
#
# The build here is the only one: it writes paw.stamp, so that
# tests/tools/env.sh finds this build and does not build again. The
# terminal, the language and the time zone come from env.sh, as in a run on
# the machine of a person.
set -eu

profile=${1:?usage: ci-lua.sh dev|release [suite options]}
shift
case "$profile" in
  dev) dir=debug ;;
  release) dir=release ;;
  *) echo "unknown cargo profile: $profile" >&2; exit 2 ;;
esac

export INSTA_UPDATE=no SCCACHE_CACHE_SIZE=2G
cargo build --locked --jobs 2 --profile "$profile" -p paw-tui -p paw-mcp -p chain-lsp
cargo build --locked --jobs 2 --profile "$profile" -p paw-plugins --example stub_clap --example stub_vst3
tools/stamp.sh . > "target/$dir/paw.stamp"
TMPDIR=/tmp PAW_TEST_PROFILE=$profile tests/tools/suite.sh "$@"
