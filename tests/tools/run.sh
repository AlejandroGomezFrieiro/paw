#!/bin/sh
# Run paw by hand in the test environment (tests/tools/env.sh): scratch
# home and XDG folders, no plugin of the machine, no desktop bus.
#
#   tests/tools/run.sh --clean --no-plugins -l tools/apidoc.lua check
#
# The binary is the one that env.sh's paw_ready gives: a paw of this
# checkout's sources, built if there is none.
# A paw that run.sh starts has PAW_TEST_UNDER_RUN. A test or a script of that
# paw that calls run.sh again would start paw processes without end, and stop
# the machine. The guard is here, in the repository, so that CI and
# contributors have it. The harness of the suite does not set the variable:
# it is the one caller that starts a paw inside a run.
if [ -n "$PAW_TEST_UNDER_RUN" ]; then
  echo "run.sh: paw does not start inside a paw that run.sh started" >&2
  exit 2
fi
PAW_ENV_BY_HAND=1
. "$(dirname "$0")/env.sh"
cd "$ROOT" || exit 1
paw_ready || exit 1
PAW_TEST_UNDER_RUN=1 exec "$BIN/paw" "$@"
