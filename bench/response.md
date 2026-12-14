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
replaced before the writer thread wrote them (`superseded`).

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
   to `bench/results/<name>.md`.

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
