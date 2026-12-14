#!/usr/bin/env bash
# The baseline of bench/response.md: three runs of the keys and of the
# cost: the large song and the small song with a fast terminal, and the
# large song with a slow terminal. Under the lock and on the cores of profile/run.sh.
#   bench/response.sh <name>   -> bench/results/<name>.jsonl, and the tables in
#                                 $BENCH_TMP/response-<name>/summary.md
# RUNS (3), SAMPLES (200), SECS (30), CORES and LOCK can be set.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
name="${1:?usage: bench/response.sh <name>}"
out="${BENCH_TMP:-/tmp/paw-bench}/response-$name"
lock="${LOCK:-/tmp/claude-1000/paw-measure.lock}"
[ -d "$(dirname "$lock")" ] || lock="${XDG_RUNTIME_DIR:-/tmp}/paw-measure.lock"
rm -rf "$out"
mkdir -p "$out"

r() { flock "$lock" taskset -c "${CORES:-16-23}" python3 "$here/profile/response.py" "$@" --out "$out" >/dev/null; }

for run in $(seq "${RUNS:-3}"); do
  for spec in "large fast" "small fast" "large slow"; do
    set -- $spec
    echo "run $run: $1 song, $2 terminal" >&2
    r keys --song "$1" --reader "$2" --run "$run" --samples "${SAMPLES:-200}"
    r cost --song "$1" --reader "$2" --run "$run" --secs "${SECS:-30}"
  done
done

cp "$out/results.jsonl" "$here/results/$name.jsonl"
python3 "$here/profile/response.py" summary "$here/results/$name.jsonl" > "$out/summary.md"
echo "bench/results/$name.jsonl, $out/summary.md" >&2
