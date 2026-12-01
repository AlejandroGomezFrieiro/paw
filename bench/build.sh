#!/usr/bin/env bash
# Build the release paw that the benchmarks measure, in the target folder of
# this checkout. The project hook refuses a release build from cargo itself;
# this is the one way for the benchmarks. Extra arguments go to cargo, for
# example `-p paw-mcp`.
set -euo pipefail
cd "$(dirname "$0")/.."
exec cargo build --release -p paw-tui "$@"
