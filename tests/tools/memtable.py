#!/usr/bin/env python3
"""Table of the resident memory of the heaviest test parts, from MEMLOG files.

  PAW_TEST_MEMLOG=$PWD/a.tsv PAW_TEST_MEMLOG_LIVE=1 tests/tools/suite.sh -j 2
  MIMALLOC_PURGE_DELAY=0 PAW_TEST_MEMLOG=$PWD/b.tsv ... tests/tools/suite.sh -j 2
  python3 tests/tools/memtable.py [--top N] a.tsv [b.tsv ...]

The first file is the base run. Each other file is a run to compare with it
(for example another purge delay, or a second run for the spread). All sizes
are in MB. Columns, per part:
  hwm      peak resident memory of the paw (VmHWM, the largest of its lines)
  rss      resident memory after the last test of the part (VmRSS)
  heap     largest Lua heap after a test, before a full cycle
  live     largest Lua heap after a test and a full cycle: what is alive
  garbage  heap - live: dead Lua data that the idle collector had not freed
  kept     rss - live - base: memory that the process holds beyond the live
           Lua data and the part-independent base (the smallest rss of any part)
  rest     hwm - heap: code, the kernel, buffers, and freed pages that the
           allocator or the Lua heap held at the peak
Then, for each other file, hwm and the difference of hwm with the base run.
"""
import sys
from collections import defaultdict


def read(path):
    parts = defaultdict(lambda: dict(hwm=0, rss=0, heap=0, live=0, tests=0))
    for line in open(path, errors="replace"):
        fields = line.rstrip("\n").split("\t")
        if len(fields) < 6:
            continue
        part, heap, rss, hwm, _name, live = fields[:6]
        row = parts[part]
        row["hwm"] = max(row["hwm"], int(hwm))
        row["rss"] = int(rss)
        row["heap"] = max(row["heap"], int(heap))
        row["live"] = max(row["live"], int(live))
        row["tests"] += 1
    return parts


def mb(kb):
    return "%6.0f" % (kb / 1024)


def main(args):
    top = 12
    if args[:1] == ["--top"]:
        top = int(args[1])
        args = args[2:]
    runs = [read(path) for path in args]
    base = runs[0]
    floor = min(row["rss"] for row in base.values())
    order = sorted(base, key=lambda part: -base[part]["hwm"])[:top]
    head = "%-28s %5s %6s %6s %6s %6s %7s %6s %6s" % ("part", "tests", "hwm", "rss", "heap", "live", "garbage", "kept", "rest")
    for number in range(1, len(runs)):
        head += " %6s %7s" % ("hwm%d" % number, "diff")
    print(head)
    for part in order:
        row = base[part]
        line = "%-28s %5d %s %s %s %s %s %s %s" % (
            part[:28], row["tests"], mb(row["hwm"]), mb(row["rss"]), mb(row["heap"]), mb(row["live"]),
            mb(row["heap"] - row["live"]).rjust(7), mb(max(0, row["rss"] - row["live"] - floor)), mb(row["hwm"] - row["heap"]),
        )
        for other in runs[1:]:
            if part in other:
                line += " %s %7.0f" % (mb(other[part]["hwm"]), (other[part]["hwm"] - row["hwm"]) / 1024)
        print(line)
    print("base floor (smallest rss of any part): %.0f MB" % (floor / 1024))
    hwms = sorted(row["hwm"] for row in base.values())
    print("parts: %d, median hwm %.0f MB, largest %.0f MB" % (len(hwms), hwms[len(hwms) // 2] / 1024, hwms[-1] / 1024))
    for number, other in enumerate(runs[1:], 1):
        diffs = sorted(abs(other[p]["hwm"] - base[p]["hwm"]) for p in base if p in other)
        top_diff = max(((other[p]["hwm"] - base[p]["hwm"]), p) for p in base if p in other)
        low_diff = min(((other[p]["hwm"] - base[p]["hwm"]), p) for p in base if p in other)
        print("run %d vs base: median |diff| %.0f MB, p90 %.0f MB, max up %.0f MB (%s), max down %.0f MB (%s)" % (
            number, diffs[len(diffs) // 2] / 1024, diffs[int(len(diffs) * 0.9)] / 1024, top_diff[0] / 1024, top_diff[1], low_diff[0] / 1024, low_diff[1]))


main(sys.argv[1:])
