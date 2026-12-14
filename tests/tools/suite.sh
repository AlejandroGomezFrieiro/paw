#!/bin/sh
# Run the Lua end-to-end suite on the dev build of this checkout (env.sh).
#
#   tests/tools/suite.sh                  every test, 4 parts at a time
#   tests/tools/suite.sh only "loop on"   the tests whose name holds the words
#   tests/tools/suite.sh only fold "K o"  the tests whose name holds any of
#                                         the words, 1 part at a time
#   tests/tools/suite.sh plugins          every test, with the dev shell's
#                                         test plugins
#   tests/tools/suite.sh plugins "words"  only some tests, with the plugins
#                                         (PAW_PLUGIN_SANDBOX=0 loads them in-process)
#
# Options go before the words above:
#
#   -j 2           run 2 parts at a time (1 to 4); if not given, 4 for a run
#                  of every test, and 1 for only or repeat
#   repeat 20      run the tests of each part 20 times in its paw, and stop
#                  after the first run that fails: it finds a flaky test
#   --shuffle 7    run the tests of each part in the order that the seed 7
#                  gives (the same seed gives the same order); with no
#                  number, a new seed, which it prints
#   --tier window  run the tests of a tier too (window, release or all;
#                  PAW_TEST_TIERS): the default run skips the tests with a
#                  tier, and names their count by tier at the end
#
# A part is a test file of tests/, or the test files of one extension. The
# Lua suite is the test binary of tests/harness: cargo nextest runs each
# part in a paw of its own, with the limits of .config/nextest.toml (the
# profiles lua and lua-one). With PAW_TEST_GROUPS=1, a run of every test
# puts the small parts in groups of up to 8 that share a paw (the start of a
# paw costs about 1.6 s), and the parts of tests/harness/alone.txt run
# alone; the parts of a group run in the order of --shuffle too. Groups are
# off by default until a measure on an idle machine shows a gain.
# A second run in the same scratch folder refuses at once (a lock on
# $SCRATCH/suite.lock), and names the running one.
# Each part also takes one of the slots of the machine ($PAW_SUITE_SLOTS
# lock files in $PAW_SUITE_LOCKS, else 4 in /tmp/paw-suite-locks), so all
# runs together start at most 4 paw processes. On a machine of 12 cores or
# more they run on a third of the cores, so that their bake and engine
# threads, which count the cores they may use, leave the rest to the builds.
# On a smaller machine (a CI runner has 4) they run on all the cores: a
# third of 4 cores is one core, where four paw processes and their threads
# would wait for each other. $PAW_SUITE_CPUS (a taskset list, for example
# 0-3) gives the cores on any machine: `PAW_SUITE_CPUS=0-3
# tests/tools/suite.sh -j 2` runs the suite as CI does. A part that runs
# longer than $PAW_SUITE_SLOW seconds (60) is named at the end, with the
# CPU time of its paws and the time that it waited for a slot.
#
# The limit of a part is $PAW_SUITE_LIMIT seconds (300), and it counts from
# the moment the part has its slot: the harness stops the paw of a part that
# runs past it, and fails the part with TIMEOUT. The wait for a slot does
# not count, and a part that waited 1 s or more says so. The timer of
# nextest counts the wait too, so .config/nextest.toml gives it a wide
# outer bound (30 minutes) that only a stuck run reaches. The file
# target/test-scratch/parts/<part>/times-ms has three numbers in ms: the
# wait for the slot, the run time and the CPU time of the part.
#
# Each paw of a part has a limit of data memory (RLIMIT_DATA, `ulimit -d`) of
# $PAW_TEST_MEMORY kB (2000000, 2 GB): a paw that allocates without end
# fails at the limit and does not stop the machine. A part whose paw used
# more than $PAW_SUITE_HEAVY kB (HEAVY_DEFAULT_KB, 500000) is named at the end (HEAVY PART).
# tests/tools/run.sh used by hand has no limit.
#
# Prints what nextest reports (the parts that fail, run long or leak), the
# quarantined tests, and the last line ("all passed" or "N failed"). The
# output of each part is in target/test-scratch/parts/<part>/suite.out, and
# all of it in target/test-scratch/suite.out, with the wall time of each
# test ("[12 ms]"). The five slowest tests are named at the end, and a part
# of a group that took 3 s or more (it belongs in tests/harness/alone.txt).
# nextest writes target/nextest/<profile>/junit.xml (each part or group, its
# result and its time).
. "$(dirname "$0")/env.sh"
cd "$ROOT" || exit 1
# The peak in kB above which the end of a run names a part (HEAVY PART).
HEAVY_DEFAULT_KB=500000
# A paw of the suite has PAW_TEST_IN_SUITE. A test that starts the suite
# again would start paw processes without end, and stop the machine.
if [ -n "$PAW_TEST_IN_SUITE" ]; then
  echo "suite.sh: the suite does not start inside a run of the suite" >&2
  exit 2
fi
jobs=
while :; do
  case "$1" in
    -j)
      jobs=$2
      case "$jobs" in
        1 | 2 | 3 | 4) ;;
        *)
          echo "suite.sh: -j takes 1 to 4, not $jobs" >&2
          exit 2
          ;;
      esac
      shift 2
      ;;
    repeat)
      case "$2" in
        "" | *[!0-9]*)
          echo "suite.sh: repeat takes a number, not '$2'" >&2
          exit 2
          ;;
      esac
      export PAW_TEST_REPEAT="$2"
      shift 2
      ;;
    --shuffle)
      case "$2" in
        "" | *[!0-9]*)
          PAW_TEST_SHUFFLE=$(($(date +%s) % 100000))
          shift
          ;;
        *)
          PAW_TEST_SHUFFLE=$2
          shift 2
          ;;
      esac
      export PAW_TEST_SHUFFLE
      echo "shuffle seed $PAW_TEST_SHUFFLE"
      ;;
    --tier)
      case "$2" in
        window | release | all) ;;
        *)
          echo "suite.sh: --tier takes window, release or all, not '$2'" >&2
          exit 2
          ;;
      esac
      PAW_TEST_TIERS="${PAW_TEST_TIERS:+$PAW_TEST_TIERS }$2"
      export PAW_TEST_TIERS
      shift 2
      ;;
    *) break ;;
  esac
done
# One run at a time in a checkout: parts write to $SCRATCH/parts, and two
# runs would corrupt each other. The lock is on fd 9, so it ends with the
# run, also after a crash. $SCRATCH/suite.running names the holder.
exec 9> "$SCRATCH/suite.lock"
if ! flock -n 9; then
  echo "suite.sh: another run holds $SCRATCH ($(cat "$SCRATCH/suite.running" 2> /dev/null)); wait for it, or use another checkout or PAW_TEST_SCRATCH" >&2
  exit 2
fi
echo "pid $$, started $(date '+%F %T')" > "$SCRATCH/suite.running"
# A build can start a daemon (the sccache server) that outlives the run:
# cargo and all it starts get no fd 9, so only this shell holds the lock.
cargo() { command cargo "$@" 9>&-; }
paw_ready || exit 1
out=$SCRATCH/suite.out

# Print the quarantined tests of the output and the last line, and exit: 0
# when the run passed, else 1. $1 is the code of the run.
slowest() {
  python3 -I - "$SCRATCH/parts" "${PAW_SUITE_SLOW:-60}" << 'PY'
import os, sys
parts = []
for folder in sorted(os.listdir(sys.argv[1])):
    path = os.path.join(sys.argv[1], folder, "times-ms")
    if os.path.isfile(path):
        waited, ran, cpu = (int(n) / 1000 for n in open(path).read().split())
        parts.append((ran, cpu, waited, folder))
parts.sort(reverse=True)
print("slowest parts: " + ", ".join("%s %.0fs" % (name, ran) for ran, _, _, name in parts[:5] if ran >= 0.5))
for ran, cpu, waited, name in parts:
    if ran > float(sys.argv[2]):
        print("SLOW PART: %s ran %.0fs with %.0fs of CPU, after a wait of %.0fs for a slot; a part over %ss makes more work than its tests check" % (name, ran, cpu, waited, sys.argv[2]))
waits = [(waited, name) for _, _, waited, name in parts if waited >= 1]
if waits:
    print("waited for a slot: %d parts, %.0fs in all, the longest %s %.0fs; the limit of a part counts after its slot" % (len(waits), sum(w for w, _ in waits), max(waits)[1], max(waits)[0]))
PY
  python3 -I - "$SCRATCH/parts" << 'PY'
import os, re, sys
result = re.compile(r"^(?:ok|skip|FAIL|quarantined) +(.*?) \[(\d+) ms\]$")
leak = re.compile(r"^(?:ok|FAIL) +(\S+) leaves no state behind")
tests, grouped = [], []
for folder in sorted(os.listdir(sys.argv[1])):
    path = os.path.join(sys.argv[1], folder, "suite.out")
    if not os.path.isfile(path):
        continue
    part_ms = 0
    for line in open(path, errors="replace"):
        line = line.rstrip("\n")
        found = result.match(line)
        if found:
            tests.append((int(found.group(2)), found.group(1)))
            part_ms += int(found.group(2))
            continue
        found = leak.match(line)
        if found:
            if os.path.isfile(os.path.join(sys.argv[1], folder, "group-parts")) and part_ms >= 3000:
                grouped.append((part_ms, found.group(1)))
            part_ms = 0
tests.sort(reverse=True)
if tests:
    print("slowest tests: " + ", ".join("%s %.1fs" % (name, ms / 1000) for ms, name in tests[:5]))
for ms, part in sorted(grouped, reverse=True):
    print("SLOW IN A GROUP: %s took %.0fs in a paw that it shares; add it to tests/harness/alone.txt" % (part, ms / 1000))
PY
}
heaviest() {
  for peak in "$SCRATCH"/parts/*/peak-kb; do
    [ -f "$peak" ] || continue
    kb=$(cat "$peak")
    if [ "${kb:-0}" -gt "${PAW_SUITE_HEAVY:-$HEAVY_DEFAULT_KB}" ]; then
      echo "HEAVY PART: $(basename "$(dirname "$peak")") used $((kb / 1024)) MB at its peak; the limit of a paw is ${PAW_TEST_MEMORY:-2000000} kB"
    fi
  done
}
tiers() {
  sed -n 's/^tier \([a-z]*\): \([0-9]*\) tests skipped.*/\1 \2/p' "$out" |
    awk '{ n[$1] += $2 } END { for (t in n) printf "tier %s: %d tests skipped (tests/tools/suite.sh --tier %s runs them)\n", t, n[t], t }' | sort
  ran=$(sed -n 's/^tier \([a-z]*\): runs$/\1/p' "$out" | sort -u | tr '\n' ' ')
  [ -n "$ran" ] && echo "tiers that ran: $ran"
  return 0
}
finish() {
  slowest
  heaviest
  tiers
  grep "^quarantined\|(quarantined, and it passed\|^repeat: " "$out"
  # Each pass ends with "all passed" or "N failed": the last line adds them.
  failed=$(sed -n 's/^\([0-9]*\) failed$/\1/p' "$out" | awk '{ n += $1 } END { print n + 0 }')
  if [ "$1" -eq 0 ] && [ "$failed" -eq 0 ]; then
    printf '\nall passed\n'
    exit 0
  fi
  # A part that hung, leaked or did not start fails with no count.
  [ "$failed" -eq 0 ] && failed=1
  printf '\n%d failed\n' "$failed"
  exit 1
}

if [ "$1" = plugins ]; then
  # The plugins' variables come from the dev shell (direnv, nix develop).
  if [ -z "$IN_NIX_SHELL" ]; then
    if [ -n "${PAW_SUITE_REEXEC:-}" ]; then
      echo "suite.sh: nix develop gave no dev shell (IN_NIX_SHELL is not set): the plugins run needs it" >&2
      exit 2
    fi
    export PAW_SUITE_REEXEC=1
    exec nix develop -c "$0" ${jobs:+-j "$jobs"} "$@" 9>&-
  fi
  # Plugins that are not in nixpkgs come in by their package's store
  # path (PAW_TEST_TONE3000, PAW_TEST_SOUNDSHED, PAW_TEST_MUSIO, and the
  # examples of extensions/plugstate/tests_frameworks.lua), or by one
  # bundle (a path that ends in .vst3, .clap or .lv2). The run is the same
  # as a run of only: each part in a paw of its own, with a scratch home
  # (some plugins write beside it, not only to XDG_CONFIG_HOME). env.sh
  # gives each paw the plugin folders of PAW_TEST_WITH_PLUGINS, and the
  # harness lets paw scan them.
  rm -rf "$SCRATCH/bundles"
  mkdir -p "$SCRATCH/bundles/clap" "$SCRATCH/bundles/vst3" "$SCRATCH/bundles/lv2"
  folders=$PAW_TEST_PLUGINS
  for pkg in "$PAW_TEST_TONE3000" "$PAW_TEST_SOUNDSHED" "$PAW_TEST_MUSIO" "$PAW_TEST_DRAGONFLY" "$PAW_TEST_ILDAEIL" \
      "$PAW_TEST_NEURALNOTE" "$PAW_TEST_DECENTSAMPLER" "$PAW_TEST_AMPLOCKER" "$PAW_TEST_DRUMLOCKER" "$PAW_TEST_MTPDK" \
      "$PAW_TEST_GUITARIX" "$PAW_TEST_RATATOUILLE" "$PAW_TEST_VOLUM" "$PAW_TEST_UGRITONE" \
      "$PAW_TEST_GUITARCATCHER" "$PAW_TEST_CIRCVIT"; do
    case "$pkg" in
      "") ;;
      *.vst3 | *.clap | *.lv2) ln -sf "$pkg" "$SCRATCH/bundles/${pkg##*.}/" ;;
      *) folders=${folders:+$folders:}$pkg/lib ;;
    esac
  done
  PAW_TEST_WITH_PLUGINS=${folders:+$folders:}$SCRATCH/bundles
  export PAW_TEST_WITH_PLUGINS
  shift
  [ -n "$1" ] && set -- only "$@"
fi

# The words of `only` go to the harness in one variable, one word on each
# line. A run of some tests, or a repeat, runs one part at a time (the
# profile lua-one); a run of every test, four (the profile lua).
profile=lua
if [ "$1" = only ]; then
  shift
  PAW_TEST_WORDS=$(printf '%s\n' "$@")
  export PAW_TEST_WORDS
  profile=lua-one
fi
[ -n "$PAW_TEST_REPEAT" ] && profile=lua-one
[ -n "${PAW_TEST_WORDS:-}" ] && export PAW_TEST_GROUPS=0
rm -rf "$SCRATCH/parts"
pin=
cores=$(nproc)
if [ -n "${PAW_SUITE_CPUS:-}" ]; then
  pin="taskset -c $PAW_SUITE_CPUS"
elif [ "$cores" -ge 12 ]; then
  pin="taskset -c 0-$((cores / 3 - 1))"
fi
if [ -n "$pin" ] && ! command -v taskset > /dev/null; then
  echo "suite.sh: taskset is not on the PATH: the suite runs on all the cores" >&2
  pin=
fi
cargo nextest run --cargo-quiet --no-run -p paw-lua-suite || exit 1
HEAVY_HELD=cargo $pin cargo nextest run --cargo-quiet --no-tests warn -p paw-lua-suite --profile "$profile" ${jobs:+--test-threads "$jobs"} 9>&-
code=$?
cat "$SCRATCH"/parts/*/suite.out > "$out" 2> /dev/null
finish "$code"
