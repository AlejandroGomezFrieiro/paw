#!/usr/bin/env bash
# The baseline of bench/response.md: three runs of the keys and of the
# cost, on the large song and the small song, with a fast and a slow
# terminal. Under the lock and on the cores of profile/run.sh.
#   bench/response.sh <name>   -> bench/results/<name>.jsonl and <name>.md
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
  for song in large small; do
    for reader in fast slow; do
      echo "run $run: keys, $song song, $reader terminal" >&2
      r keys --song "$song" --reader "$reader" --run "$run" --samples "${SAMPLES:-200}"
    done
    echo "run $run: cost, $song song" >&2
    r cost --song "$song" --run "$run" --secs "${SECS:-30}"
  done
  echo "run $run: cost, large song, slow terminal" >&2
  r cost --song large --reader slow --run "$run" --secs "${SECS:-30}"
done

cp "$out/results.jsonl" "$here/results/$name.jsonl"
python3 "$here/profile/response.py" summary "$here/results/$name.jsonl" > "$here/results/$name.md"
echo "bench/results/$name.jsonl, bench/results/$name.md" >&2
