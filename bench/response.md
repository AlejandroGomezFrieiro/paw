# Key response and the cost of the terminal

`response.py` measures the response of keys and the cost of the
terminal on one song. Here you find how to run it, and gives the
baseline on main. The script is
[profile/response.py](profile/response.py). It uses the pseudo-terminal
and the control socket of [profile/drive.py](profile/drive.py)
([profile.md](profile.md)).

## What the bench measures

`response.py keys` types each class of key in the arrange view, and
measures each sample:

| Class | Keys | Before the samples |
| --- | --- | --- |
| motion | `j` and `k` in turns | none |
| selection | `j` and `k` in turns, in visual mode | `v` |
| paste | `p` | `yy` on the first clip |
| undo | `u`, after each `p` | `yy` on the first clip |

Each class runs while the song stops and while it plays in a loop. Each
class runs with the keys of paw and with Lua mappings. A Lua mapping is
a function key (`<F5>` to `<F8>`) that calls `paw.keymap.normal` with the
same key. Ten samples of each class run first and are not kept.

Each sample has these stages:

| Field | From | To |
| --- | --- | --- |
| `input_ms` | The driver writes the key. | The input thread of paw reads it. |
| `kernel_ms` | The input thread reads the key. | The first byte of the next frame comes to the terminal. |
| `write_ms` | The first byte of the frame. | The last byte of the frame. |
| `visible_ms` | The driver writes the key. | The last byte of the frame. |

The bench finds the read of the input thread from the count of bytes that
the thread read (`rchar` in `/proc/<pid>/task/<tid>/io`). The driver
polls that count. `kernel_ms` holds the turn of the kernel, the draw and
the compare of the writer thread. `visible_ms` is a proxy. No terminal
program parses the frame and no screen shows it, so the time to show the
frame is not measured.

Each sample also has counters that the load of the machine does not
change:

- `kernel_ki` and `writer_ki`: the thousands of instructions in user
  space of the kernel thread and of the writer thread (`paw-terminal`).
  The counter of the kernel (`perf_event_open`) gives them, without
  `perf`.
- `kernel_cpu_us` and `writer_cpu_us`: the processor time of the two
  threads (`schedstat`). The load changes these less than the wall time.
- `bytes`, `frame_bytes` and `frames`: what the terminal got.

The frame of a key is the first whole frame that paw starts to write
after the input thread reads the key. The bench knows where that frame
starts in the stream of bytes: the bytes that it read, and the bytes that
wait in the pseudo-terminal (`FIONREAD`). So a slow terminal does not
give the key an old frame that waited in the pseudo-terminal.

A sample with no frame in 5 seconds has no latency. The summary counts it
in the column `Absent`, and never as a latency of zero.

While the song plays, the first frame after the read can be a frame of the playhead.
The kernel can draw that frame before it reads the key. A slow terminal
can also get a frame that the writer thread took before the key. In
both cases the value is short by one frame at most.

For each class, the bench also counts the frames that the kernel drew
(`paw.api.ui_frames`: whole, live and cursor frames) and the frames that
the terminal got. The difference is the frames that a newer frame
replaced before the writer thread wrote them (`superseded`). With a slow terminal,
frames of one class can reach the terminal in the next class. So the
summary also gives the sum over all the classes of one state, and only
that sum is exact.

`response.py cost` measures four modes for `--secs` seconds each, in the
terminal and headless (the same engine and song, with no view):

- `idle`: the song is open and nothing moves.
- `play`: the song plays in a loop.
- `record`: a take records from the test input of the null backend,
  with a safety copy each 5 seconds (`paw.opt.autosave = 5`).
- `scroll`: `zl` and `zh` in turns, each 50 ms. Headless, the keys go
  to the `keys` method of the control socket.

For each mode, it gives the processor time, the instructions and the
wake events (context switches) of each thread. It also gives the bytes
and frames that the terminal got, the frames that the kernel drew, the
resident memory and the xruns. The summary subtracts idle with the view from each mode,
and the same mode headless from the mode with the view. The time that a
graphics card spends on the terminal is not measured, because no terminal
program draws.

## How to run it

1. Build the release paw: `bench/build.sh`.
2. Run the whole baseline: `bench/response.sh <name>`. It runs `keys` and
   `cost` three times on three setups: the large song and the small song
   with a fast terminal, and the large song with a slow terminal. It runs
   on the cores and under the lock of `profile/run.sh`.
   The raw results go to `bench/results/<name>.jsonl`, and the tables go
   to `$BENCH_TMP/response-<name>/summary.md`.

To run one part, use the script directly:

```sh
flock /tmp/claude-1000/paw-measure.lock taskset -c 16-23 \
  python3 bench/profile/response.py keys --song small --samples 50
```

| Option | Effect |
| --- | --- |
| `--song large` or `small` | The large song of the profile (64 parts, 2 000 clips, 50 000 notes) or a small song (8 parts, 32 clips, 800 notes). |
| `--samples N` | The samples of each class (default 200). |
| `--reader fast` or `slow[:BYTES]` | The terminal reads as fast as it can, or BYTES each second in reads of 1 024 bytes (default 16 384). |
| `--secs N` | The length of each mode of `cost` (default 30). |
| `--run N` | The number of the run in the results. |
| `--only NAMES` | Only these groups of `keys` (`motion`, `selection`, `edit`) or modes of `cost`. |
| `--out DIR` | The results and the scratch folders (default `$BENCH_TMP/response`). |

To make the tables of results files:
`python3 bench/profile/response.py summary <file.jsonl>...`.

To compare a change with the baseline, run `bench/response.sh` on both
builds, and compare the counters first. A difference of the times that
is smaller than the spread of the runs is no measurable difference.

## The baseline of 2026-12-14

`bench/response.sh response-2026-12-14` made the raw samples in
[results/response-2026-12-14.jsonl](results/response-2026-12-14.jsonl).
To get all the tables, run
`python3 bench/profile/response.py summary bench/results/response-2026-12-14.jsonl`.

The setup of the runs:

| Item | Value |
| --- | --- |
| Revision | The binary of main at `473cd9c`. The branch of the bench changes no Rust. |
| Build | `bench/build.sh`: the release profile, `lto = "thin"` |
| Processor | AMD Ryzen AI 9 HX 370, cores 16 to 23 (`taskset`) |
| Load average | 7 to 48 during the runs, on a shared machine |
| Terminal | The pseudo-terminal of the driver, 187 by 56 cells, `TERM=xterm-256color` |
| Graphics card, font, refresh rate | Not measured: no terminal program draws |
| Audio | The null backend, 48 000 Hz, blocks of 512 frames, 8 threads |
| Slow terminal | 16 384 bytes each second |
| Samples | 3 runs, 200 samples of each class in each run |

The next table gives the latency in ms of the keys of paw and of Lua
mappings. It is for the large song and a fast terminal. `ki` is the median of
the thousands of instructions of the kernel thread for one key:

| State | Class | paw p50 | p95 | p99 | ki | Lua p50 | p95 | p99 | ki |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `stopped` | motion | 11.8 | 23.8 | 40.7 | 8 039 | 18.3 | 40.4 | 60.0 | 12 460 |
| `stopped` | selection | 10.3 | 30.8 | 58.0 | 11 853 | 5.0 | 25.8 | 42.0 | 12 808 |
| `stopped` | paste | 14.1 | 64.7 | 104.0 | 85 241 | 43.1 | 119.7 | 168.9 | 111 260 |
| `stopped` | undo | 9.8 | 43.2 | 88.0 | 83 822 | 27.3 | 76.8 | 111.4 | 92 351 |
| `playing` | motion | 11.9 | 22.4 | 28.4 | 9 467 | 5.8 | 25.5 | 38.2 | 14 032 |
| `playing` | selection | 4.2 | 7.6 | 13.4 | 13 431 | 5.0 | 14.3 | 29.2 | 14 400 |
| `playing` | paste | 16.9 | 61.7 | 95.4 | 83 287 | 31.3 | 96.1 | 150.6 | 108 496 |
| `playing` | undo | 13.0 | 52.1 | 78.2 | 80 062 | 30.3 | 68.1 | 112.1 | 88 271 |

The cost of the view on the large song with a fast terminal. Each value
is the median of the 3 runs:

| Mode | Kernel thread, % of a core | Kernel thread headless | Instructions of the view, M/s | kB/s | Frames/s |
| --- | ---: | ---: | ---: | ---: | ---: |
| idle | 0.00 | 0.01 | 0.0 | 0.0 | 0.0 |
| play | 2.10 | 0.23 | 26.8 | 11.2 | 57.2 |
| record | 2.28 | 0.16 | 39.6 | 11.2 | 57.4 |
| scroll | 4.45 | 2.29 | 215.3 | 240.3 | 20.4 |

These are the results that the next work can use:

- The wall times move with the load. The p50 of one class moves from
  4.5 ms to 19.8 ms between runs. Compare the instructions first.
- A motion with the key of paw runs 8.0 million instructions on the
  kernel thread of the large song, and 3.6 million on the small song. A
  Lua mapping of the same key runs 12.5 million. The cost grows with the
  song, not with the change on the screen.
- A paste or an undo runs 80 to 85 million instructions on the large
  song, and the Lua mapping adds 8 to 26 million.
- A song that plays draws 57 frames each second, and the kernel thread
  uses 2 to 3 percent of a core for them. Headless, the same playback
  uses 0.2 percent. Idle draws no frame and writes no byte.
- The scroll keys draw whole frames. Each key writes about 12 kB, and
  the kernel thread runs more than 10 times the instructions of the same keys
  headless.
- With the slow terminal, the playback (11 kB/s) fills most of the link.
  A paste or an undo while the song plays then takes 285 to 333 ms at
  p50, and about 1 100 frames of each run are superseded. While the
  scroll keys run, the kernel draws 20 frames each second and the
  terminal gets 1.8.
- 2 of the 1 200 samples of the motion keys of paw on the small song,
  while it stops, have no frame in 5 seconds. The summary counts them as
  absent.
- The null backend gave no xrun in any run.
- `write_ms` is 0 for most frames, because a fast reader reads a whole
  frame in one read. The work of the writer thread is in `writer_ki`.

The bench does not measure the time that a terminal program takes to
parse and show a frame. It also does not measure the graphics card.
