#!/usr/bin/env python3
"""Key response and the cost of the terminal on one song: bench/response.md.

    response.py keys [options]      the latency of each class of key
    response.py cost [options]      the cost of the view, against the same
                                    engine without a view
    response.py summary FILE...     Markdown tables of the results

paw runs as drive.py runs it (bench/profile.md): --clean --no-plugins
--audio null, scratch folders, a private pseudo-terminal of 187 by 56
cells, and a control socket. The pseudo-terminal stands for the terminal:
no terminal program parses the bytes, and no screen shows them.

keys: each class of key (motion, selection, paste, undo), while the song
is stopped and while it plays, with the keys of paw and with Lua mappings
that type the same keys. For each sample:
  input_ms    the key written, to the read of the input thread of paw
              (the count of bytes that the thread read, rchar of
              /proc/<pid>/task/<tid>/io, polled)
  kernel_ms   that read, to the first byte of the first frame that paw
              starts to write after it (bytes that wait in the
              pseudo-terminal are older): the turn of the kernel, the
              draw, the compare of the writer thread, and the wait of a
              slow terminal
  write_ms    the first byte of that frame, to its last byte
  visible_ms  the key written, to the last byte of its frame: a proxy of
              the visible latency, because the time that a terminal takes
              to parse and show the frame is not measured
and the counters that the load does not change: the instructions in user
space and the processor time of the kernel thread and of the writer
thread, and the bytes. A sample with no frame is absent, and never a
latency of zero. While the song plays, the first frame after the read can
be a frame of the playhead that the kernel drew before it read the key,
so a value can be short by one frame at most.

cost: idle, playback, recording with safety copies, and scrolling, each
for --secs seconds, in the terminal and headless (the same engine, no
view). For each: the processor time, the instructions and the wake events
(context switches) of each thread, the bytes and frames that the terminal
got, the frames that the kernel drew, the resident memory and the xruns.

Options:
  --paw PATH          the binary (as drive.py picks it)
  --out DIR           results and scratch (default $BENCH_TMP/response)
  --song large|small  the large song of the profile (64 parts, 2 000
                      clips, 50 000 notes) or a small one (8 parts, 32
                      clips, 800 notes)
  --samples N         samples of each class (default 200)
  --reader fast|slow[:BYTES]
                      how fast the terminal reads: as fast as it can, or
                      BYTES each second in reads of 1 024 bytes (default
                      16384), as a slow link does
  --secs N            cost: the length of each measurement (default 30)
  --run N             the number of the run, for the results
  --only NAMES        keys: only these classes, comma-separated
"""

import ctypes
import fcntl
import json
import os
import platform
import re
import shutil
import socket
import struct
import subprocess
import sys
import termios
import threading
import time

import drive

HERE = drive.HERE
REPO = drive.REPO

SYNC_START = drive.SYNC_START
SYNC_END = drive.SYNC_END
CURSOR = re.compile(rb"\x1b\[(\d+);(\d+)H\x1b\[\?25h")

SONGS = {"large": ("64", "2000", "50000"), "small": ("8", "32", "800")}

KEYS = {"j": b"j", "k": b"k", "p": b"p", "u": b"u"}
MAPPED = {"j": b"\x1b[15~", "k": b"\x1b[17~", "p": b"\x1b[18~", "u": b"\x1b[19~"}
MAPPINGS_LUA = r"""
for name, keys in pairs({ ["<F5>"] = "j", ["<F6>"] = "k", ["<F7>"] = "p", ["<F8>"] = "u" }) do
  paw.keymap.set(name, function() paw.keymap.normal(keys) end, { mode = { "n", "x" } })
end
"""

GROUPS = {
    "motion": {"steps": [("motion", "j"), ("motion", "k")], "before": [], "after": []},
    "selection": {"steps": [("selection", "j"), ("selection", "k")], "before": [b"v"], "after": [b"\x1b"]},
    "edit": {"steps": [("paste", "p"), ("undo", "u")], "before": [b"yy"], "after": []},
}

SYS_PERF_EVENT_OPEN = {"x86_64": 298, "aarch64": 241}
EXCLUDE_KERNEL, EXCLUDE_HV = 5, 6


class Opts:
    pass


class Frame:
    """One frame that the terminal got: the time of its first and last
    byte in ms, its bytes, and the cell where it put the cursor."""

    __slots__ = ("start", "offset", "end", "bytes", "cursor")

    def __init__(self, start, offset):
        self.start = start
        self.offset = offset
        self.end = None
        self.bytes = 0
        self.cursor = None


class FrameLog:
    """What paw writes to its terminal, read on a thread at a set speed.
    `per_second` None reads as fast as the bytes come."""

    def __init__(self, fd, per_second=None, chunk=1024):
        self.fd = fd
        self.per_second = per_second
        self.chunk = chunk if per_second else 1 << 16
        self.lock = threading.Condition()
        self.frames = []
        self.total = 0
        self.last_byte = drive.now_ms()
        self.closed = False
        self.answered = False
        self.current = None
        self.body = bytearray()
        self.tail = b""
        threading.Thread(target=self.read, daemon=True).start()

    def read(self):
        while True:
            try:
                chunk = os.read(self.fd, self.chunk)
            except OSError:
                chunk = b""
            t = drive.now_ms()
            with self.lock:
                if not chunk:
                    self.closed = True
                    self.lock.notify_all()
                    return
                self.take(chunk, t)
                self.lock.notify_all()
            if self.per_second:
                time.sleep(len(chunk) / self.per_second)

    def take(self, chunk, t):
        base = self.total - len(self.tail)
        self.total += len(chunk)
        self.last_byte = t
        buf = self.tail + chunk
        if not self.answered and b"\x1b[c" in buf:
            self.answered = True
            os.write(self.fd, b"\x1b[?62;22c")
        seen = len(self.tail)
        pos = 0
        while True:
            i_s = buf.find(SYNC_START, max(pos, seen - len(SYNC_START) + 1))
            i_e = buf.find(SYNC_END, max(pos, seen - len(SYNC_END) + 1))
            if i_s < 0 and i_e < 0:
                break
            if i_e < 0 or 0 <= i_s < i_e:
                self.current = Frame(t, base + i_s)
                self.body = bytearray()
                pos = i_s + len(SYNC_START)
            else:
                if self.current is not None:
                    self.body += buf[max(pos, seen):i_e]
                    self.close_frame(t)
                pos = i_e + len(SYNC_END)
        if self.current is not None:
            self.body += buf[max(pos, seen):]
        self.tail = buf[-8:]

    def close_frame(self, t):
        frame = self.current
        frame.end = t
        frame.bytes = len(self.body)
        found = CURSOR.findall(bytes(self.body[-32:]))
        if found:
            row, col = found[-1]
            frame.cursor = (int(row), int(col))
        self.frames.append(frame)
        self.current = None
        self.body = bytearray()

    def count(self):
        with self.lock:
            return len(self.frames)

    def mark(self):
        """The offset in the stream of the next byte that paw writes: the
        bytes read and the bytes that wait in the pseudo-terminal."""
        with self.lock:
            waiting = struct.unpack("i", fcntl.ioctl(self.fd, termios.FIONREAD, b"\0\0\0\0"))[0]
            return self.total + waiting

    def first_from(self, offset, timeout_s):
        """The first whole frame that paw started to write at the offset or
        later, or None when none comes in timeout_s."""
        end = time.monotonic() + timeout_s
        with self.lock:
            while True:
                hit = next((f for f in self.frames[-256:] if f.offset >= offset), None)
                if hit is not None or self.closed:
                    return hit
                left = end - time.monotonic()
                if left <= 0:
                    return None
                self.lock.wait(left)

    def wait_frames(self, n, timeout):
        end = time.monotonic() + timeout
        with self.lock:
            while len(self.frames) < n and not self.closed:
                left = end - time.monotonic()
                if left <= 0:
                    return False
                self.lock.wait(left)
            return len(self.frames) >= n

    def wait_quiet(self, quiet_ms, timeout):
        end = drive.now_ms() + timeout * 1000
        while drive.now_ms() < end:
            with self.lock:
                idle = drive.now_ms() - self.last_byte
            if idle >= quiet_ms:
                return True
            time.sleep(min(quiet_ms - idle, 50) / 1000)
        return False


class ThreadCounter:
    """The instructions in user space of one thread, from the counter of
    the kernel (perf_event_open). The load of the machine does not change
    the count. `value` is None when the counter cannot open."""

    def __init__(self, tid):
        self.fd = None
        number = SYS_PERF_EVENT_OPEN.get(platform.machine())
        if tid is None or number is None:
            return
        flags = (1 << EXCLUDE_KERNEL) | (1 << EXCLUDE_HV)
        head = struct.pack("IIQQQQQ", 0, 128, 1, 0, 0, 0, flags)
        attr = ctypes.create_string_buffer(head + b"\0" * (128 - len(head)), 128)
        fd = ctypes.CDLL(None, use_errno=True).syscall(number, attr, tid, -1, -1, 0)
        self.fd = fd if fd >= 0 else None

    def value(self):
        if self.fd is None:
            return None
        try:
            return struct.unpack("Q", os.read(self.fd, 8))[0]
        except OSError:
            return None

    def close(self):
        if self.fd is not None:
            os.close(self.fd)
            self.fd = None


def proc_field(path, name):
    try:
        with open(path) as f:
            for line in f:
                key, _, value = line.partition(":")
                if key == name:
                    return int(value.split()[0])
    except OSError:
        pass
    return None


class InputProbe:
    """When the input thread of paw read a key: it polls the count of bytes
    that the thread read (rchar). The thread is the one whose count goes up
    after the first key."""

    def __init__(self, pid):
        self.pid = pid
        self.fd = None

    def counts(self):
        out = {}
        for tid in os.listdir(f"/proc/{self.pid}/task"):
            value = proc_field(f"/proc/{self.pid}/task/{tid}/io", "rchar")
            if value is not None:
                out[int(tid)] = value
        return out

    def find(self, write):
        """Write a key with `write` and keep the thread that read it."""
        before = self.counts()
        write()
        end = time.monotonic() + 2
        while time.monotonic() < end:
            after = self.counts()
            grown = [tid for tid, n in after.items() if n > before.get(tid, n) and tid != self.pid]
            if grown:
                self.fd = os.open(f"/proc/{self.pid}/task/{grown[0]}/io", os.O_RDONLY)
                return grown[0]
            time.sleep(0.001)
        return None

    def rchar(self):
        text = os.pread(self.fd, 512, 0).decode()
        return int(text.split("rchar:", 1)[1].split()[0])

    def wait_read(self, before, timeout_s=2):
        """The time in ms when the count went past `before`, or None."""
        if self.fd is None:
            return None
        end = time.monotonic() + timeout_s
        while time.monotonic() < end:
            if self.rchar() > before:
                return drive.now_ms()
        return None


class Probe:
    """The counters of the kernel thread and of the writer thread."""

    def __init__(self, paw):
        self.paw = paw
        self.writer = drive.writer_tid(paw)
        self.kernel_count = ThreadCounter(paw.pid)
        self.writer_count = ThreadCounter(self.writer)

    def cpu_ns(self, tid):
        try:
            with open(f"/proc/{self.paw.pid}/task/{tid}/schedstat") as f:
                return int(f.read().split()[0])
        except (OSError, TypeError):
            return 0

    def read(self):
        return (self.kernel_count.value(), self.writer_count.value(),
                self.cpu_ns(self.paw.pid), self.cpu_ns(self.writer))

    def close(self):
        self.kernel_count.close()
        self.writer_count.close()


def delta(a, b):
    return None if a is None or b is None else b - a


def ms(value):
    return None if value is None else round(value, 3)


def sample(paw, probe, inputs, data, playing, gap_ms):
    """One key: its stages, its counters and its frames."""
    log = paw.screen
    before = probe.read()
    frames0, bytes0 = log.count(), log.total
    read0 = inputs.rchar() if inputs.fd is not None else None
    t0 = drive.now_ms()
    paw.key(data)
    t_in = inputs.wait_read(read0) if read0 is not None else None
    frame = log.first_from(log.mark(), 5)
    if playing:
        time.sleep(gap_ms / 1000)
    else:
        log.wait_quiet(gap_ms, 10)
    after = probe.read()
    rec = {
        "input_ms": ms(delta(t0, t_in)),
        "kernel_ki": delta(before[0], after[0]),
        "writer_ki": delta(before[1], after[1]),
        "kernel_cpu_us": round((after[2] - before[2]) / 1e3, 1),
        "writer_cpu_us": round((after[3] - before[3]) / 1e3, 1),
        "frames": log.count() - frames0,
        "bytes": log.total - bytes0,
    }
    for name in ("kernel_ki", "writer_ki"):
        if rec[name] is not None:
            rec[name] = round(rec[name] / 1e3, 1)
    if frame is None:
        rec["missing"] = True
        return rec
    rec["kernel_ms"] = ms(delta(t_in, frame.start))
    rec["write_ms"] = ms(frame.end - frame.start)
    rec["visible_ms"] = ms(frame.end - t0)
    rec["frame_bytes"] = frame.bytes
    return rec


def gap_of(i):
    """The wait after a sample while the song plays: 30 ms and a spread of
    0 to 16 ms in a fixed order, so the keys fall at each phase of the
    frames of the playhead."""
    return 30 + (i * 7) % 17


def presented(paw):
    counts = paw.eval("return paw.api.ui_frames()")
    return counts["full"] + counts["live"] + counts["moved"]


def load1():
    return float(open("/proc/loadavg").read().split()[0])


def run_group(paw, probe, inputs, opts, group, mapped, playing):
    """The samples of each class of one group, in turns: {class: [sample]},
    and the frames that the kernel drew and the terminal got."""
    spec = GROUPS[group]
    table = MAPPED if mapped else KEYS
    for data in spec["before"]:
        paw.key(data)
        time.sleep(drive.APART_S)
    paw.screen.wait_quiet(200, 10)
    drawn0, written0, load0 = presented(paw), paw.screen.count(), load1()
    out = {}
    steps = spec["steps"]
    for i in range(opts.samples * len(steps)):
        cls, key = steps[i % len(steps)]
        gap = gap_of(i) if playing else QUIET_MS
        out.setdefault(cls, []).append(sample(paw, probe, inputs, table[key], playing, gap))
    for data in spec["after"]:
        paw.key(data)
        time.sleep(drive.APART_S)
    paw.screen.wait_quiet(200, 10)
    drawn = presented(paw) - drawn0
    written = paw.screen.count() - written0
    return out, {"presented": drawn, "written": written, "superseded": drawn - written, "load1": [load0, load1()]}


FIELDS = ("input_ms", "kernel_ms", "write_ms", "visible_ms", "kernel_ki", "writer_ki", "kernel_cpu_us",
          "writer_cpu_us", "frames", "bytes", "frame_bytes")


def columns(samples):
    """The samples as one list for each field; a missing sample has None."""
    return {field: [s.get(field) for s in samples] for field in FIELDS}


def emit(opts, record):
    record.update({"run": opts.run, "song": opts.song, "reader": opts.reader_name})
    line = json.dumps(record, separators=(",", ":"))
    with open(os.path.join(opts.out, "results.jsonl"), "a") as f:
        f.write(line + "\n")
    print(json.dumps({k: v for k, v in record.items() if k != "samples"}), flush=True)


def make_song(opts):
    """The folder of the song, made by profile/project.lua when it is not there."""
    folder = os.path.join(opts.out, "song-" + opts.song)
    if not os.path.exists(os.path.join(folder, "project.toml")):
        gen = os.path.join(opts.out, "gen")
        env = dict(os.environ, XDG_CONFIG_HOME=gen, XDG_DATA_HOME=gen, XDG_STATE_HOME=gen, XDG_CACHE_HOME=gen)
        subprocess.run([opts.paw, "--clean", "--no-plugins", "-l", os.path.join(HERE, "project.lua"), folder,
                        *SONGS[opts.song]], env=env, check=True, stdout=subprocess.DEVNULL)
    return folder


def scratch_copy(opts, folder, name):
    """A copy of the song that a run can change: a take, safety copies."""
    copy = os.path.join(opts.out, "scratch", name)
    shutil.rmtree(copy, ignore_errors=True)
    shutil.copytree(folder, copy)
    return copy


def screen_of(opts):
    return lambda fd: FrameLog(fd, opts.per_second)


def open_paw(opts, project, headless=False):
    """paw in its pseudo-terminal, connected; in the terminal it waits for
    the first frame and a quiet screen."""
    extra = ["--headless"] if headless else []
    paw = drive.Paw(opts, project, extra, screen=screen_of(opts))
    if not headless and not paw.screen.wait_frames(1, 120):
        paw.quit(2)
        raise RuntimeError("no first frame")
    paw.connect()
    paw.eval("paw.opt.budget_ms = 0")
    if not headless:
        paw.screen.wait_quiet(500, 60)
    return paw


def play(paw):
    paw.eval("paw.api.transport_set('loop_enabled', true); paw.api.transport_play()")
    time.sleep(1)


def pins(opts, paw):
    """What the results depend on, as a record."""
    def run(*argv):
        try:
            return subprocess.run(argv, cwd=REPO, capture_output=True, text=True).stdout.strip()
        except OSError:
            return None
    model = None
    for line in open("/proc/cpuinfo"):
        if line.startswith("model name"):
            model = line.split(":", 1)[1].strip()
            break
    engine = paw.eval("local e = paw.api.engine_get(); return { rate = e.sample_rate, "
                      "buffer = e.buffer_size, backend = e.backend, threads = e.threads }")
    return {
        "bench": "pins",
        "revision": run("git", "rev-parse", "HEAD"),
        "dirty": bool(run("git", "status", "--porcelain", "--untracked-files=no")),
        "binary": opts.paw,
        "binary_mtime": int(os.path.getmtime(opts.paw)),
        "release_profile": run("sed", "-n", "/^\\[profile.release\\]/,/^\\[/p", "Cargo.toml"),
        "cpu": model,
        "cores": sorted(os.sched_getaffinity(0)),
        "kernel": platform.release(),
        "size": [opts.cols, opts.rows],
        "terminal": "the pseudo-terminal of the driver, TERM=xterm-256color; no terminal program",
        "gpu": None, "font": None, "refresh_hz": None,
        "audio": engine,
        "reader": opts.reader_name,
        "load1": load1(),
    }


def scenario_keys(opts):
    folder = make_song(opts)
    for playing in (False, True):
        state = "playing" if playing else "stopped"
        project = scratch_copy(opts, folder, f"keys-{state}")
        paw = open_paw(opts, project)
        try:
            if not playing:
                emit(opts, dict(pins(opts, paw), scenario="keys"))
            paw.eval(MAPPINGS_LUA)
            inputs = InputProbe(paw.pid)
            inputs.find(lambda: paw.key(b"j"))
            paw.screen.wait_quiet(200, 10)
            paw.key(b"k")
            paw.screen.wait_quiet(200, 10)
            probe = Probe(paw)
            if playing:
                play(paw)
            for group in GROUPS:
                if opts.only and group not in opts.only:
                    continue
                for mapped in (False, True):
                    warm = opts.samples
                    opts.samples = WARM_UP
                    run_group(paw, probe, inputs, opts, group, mapped, playing)
                    opts.samples = warm
                    out, frames = run_group(paw, probe, inputs, opts, group, mapped, playing)
                    for cls, samples in out.items():
                        emit(opts, {"bench": "keys", "state": state, "keys": "lua" if mapped else "paw",
                                    "class": cls, "n": len(samples),
                                    "missing": sum(1 for s in samples if s.get("missing")),
                                    "input_probe": inputs.fd is not None, "counters": probe.kernel_count.fd is not None,
                                    "frames": frames, "samples": columns(samples)})
            probe.close()
        finally:
            paw.quit()


WARM_UP = 10
QUIET_MS = 100


RECORD_LUA = r"""
paw.opt.autosave = 5
paw.api.engine_restart({ backend = 'null', test_input = { frequency = 440, level = -12, channels = 2 } })
local id = paw.api.part_add({ name = 'Take' })
paw.api.part_set(id, { input = '1', armed = true })
paw.flush()
paw.api.transport_set('loop_enabled', false)
paw.commands.exec('transport.record')
"""

COST_MODES = ("idle", "play", "record", "scroll")
SCROLL_EVERY_S = 0.05


def thread_table(pid):
    """{tid: [name, ns on the processor, wake events]} of each thread."""
    out = {}
    base = f"/proc/{pid}/task"
    for tid in os.listdir(base):
        try:
            name = open(f"{base}/{tid}/comm").read().strip()
            ns = int(open(f"{base}/{tid}/schedstat").read().split()[0])
        except OSError:
            continue
        wakes = sum(proc_field(f"{base}/{tid}/status", k) or 0
                    for k in ("voluntary_ctxt_switches", "nonvoluntary_ctxt_switches"))
        out[int(tid)] = ["kernel" if int(tid) == pid else name, ns, wakes]
    return out


def engine_counts(paw):
    return paw.eval("local cpu, xruns = paw.api.engine_load(); local f = paw.api.ui_frames(); "
                    "return { xruns = xruns, presented = f.full + f.live + f.moved }")


def by_name(before, after, counters, counts_before):
    """The time, wake events and instructions of each name of thread."""
    out = {}
    for tid, (name, ns, wakes) in after.items():
        _, ns0, wakes0 = before.get(tid, (name, 0, 0))
        row = out.setdefault(name, {"cpu_ms": 0.0, "wakes": 0, "instructions_m": 0.0})
        row["cpu_ms"] += (ns - ns0) / 1e6
        row["wakes"] += wakes - wakes0
        count = counters.get(tid)
        value = count.value() if count else None
        if value is not None and counts_before.get(tid) is not None:
            row["instructions_m"] += (value - counts_before[tid]) / 1e6
    for row in out.values():
        row["cpu_ms"] = round(row["cpu_ms"], 2)
        row["instructions_m"] = round(row["instructions_m"], 2)
    return out


def scroll_for(paw, secs, view):
    """zl and zh in turns every SCROLL_EVERY_S, typed in the terminal or,
    without a view, sent as keys on the control socket."""
    end = time.monotonic() + secs
    i = 0
    while time.monotonic() < end:
        keys = "zl" if i % 2 == 0 else "zh"
        if view:
            paw.key(keys.encode())
        else:
            paw.sock.sendall((json.dumps({"id": None, "method": "keys", "params": [keys]}) + "\n").encode())
        i += 1
        time.sleep(SCROLL_EVERY_S)
    return i


def scenario_cost(opts):
    folder = make_song(opts)
    first = True
    for mode in COST_MODES:
        for view in (True, False):
            if opts.only and mode not in opts.only:
                continue
            project = scratch_copy(opts, folder, f"cost-{mode}")
            paw = open_paw(opts, project, headless=not view)
            try:
                if first:
                    emit(opts, dict(pins(opts, paw), scenario="cost"))
                    first = False
                if mode == "play":
                    play(paw)
                elif mode == "record":
                    paw.eval(RECORD_LUA)
                time.sleep(2)
                before = thread_table(paw.pid)
                counters = {tid: ThreadCounter(tid) for tid in before}
                counts0 = {tid: c.value() for tid, c in counters.items()}
                engine0 = engine_counts(paw)
                bytes0, written0, mem0, load0 = paw.screen.total, paw.screen.count(), paw.memory(), load1()
                keys = scroll_for(paw, opts.secs, view) if mode == "scroll" else 0
                if mode != "scroll":
                    time.sleep(opts.secs)
                after = thread_table(paw.pid)
                threads = by_name(before, after, counters, counts0)
                engine1 = engine_counts(paw)
                emit(opts, {
                    "bench": "cost", "mode": mode, "view": view, "secs": opts.secs, "keys_typed": keys,
                    "threads": threads,
                    "cpu_ms": round(sum(t["cpu_ms"] for t in threads.values()), 2),
                    "instructions_m": round(sum(t["instructions_m"] for t in threads.values()), 2),
                    "wakes": sum(t["wakes"] for t in threads.values()),
                    "bytes": paw.screen.total - bytes0,
                    "frames_written": paw.screen.count() - written0,
                    "frames_presented": engine1["presented"] - engine0["presented"],
                    "xruns": engine1["xruns"] - engine0["xruns"],
                    "memory_kb_before": mem0, "memory_kb": paw.memory(),
                    "recording": paw.eval("return paw.api.transport_get().recording"),
                    "gpu_busy_ms": None,
                    "load1": [load0, load1()],
                })
                for c in counters.values():
                    c.close()
            finally:
                paw.quit()


def percentile(values, p):
    """The nearest-rank percentile of the values that are not None."""
    vals = sorted(v for v in values if v is not None)
    if not vals:
        return None
    return vals[min(len(vals) - 1, max(0, -(-len(vals) * p // 100) - 1))]


def cell(value, digits=2):
    return "not measured" if value is None else f"{value:.{digits}f}"


def spread(runs, field, p):
    """The smallest and largest percentile p of the field over the runs."""
    vals = [percentile(r["samples"][field], p) for r in runs]
    vals = [v for v in vals if v is not None]
    return f"{min(vals):.2f} to {max(vals):.2f}" if vals else "not measured"


def summary_keys(records):
    groups = {}
    for r in records:
        groups.setdefault((r["song"], r["reader"], r["state"], r["class"], r["keys"]), []).append(r)
    print("| Song | Reader | State | Class | Keys | Runs | n | Absent | visible p50 | p95 | p99 "
          "| p50 of each run | input p50 | kernel p50 | write p50 | kernel ki | writer ki | bytes | superseded |")
    print("| --- | --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | --- | ---: | ---: | ---: "
          "| ---: | ---: | ---: | ---: |")
    for key in sorted(groups):
        runs = groups[key]
        pooled = {f: [v for r in runs for v in r["samples"][f]] for f in FIELDS}
        superseded = sum(r["frames"]["superseded"] for r in runs)
        input_probe = all(r.get("input_probe") for r in runs)
        print("| " + " | ".join([
            *key, str(len(runs)), str(sum(r["n"] for r in runs)), str(sum(r["missing"] for r in runs)),
            cell(percentile(pooled["visible_ms"], 50)), cell(percentile(pooled["visible_ms"], 95)),
            cell(percentile(pooled["visible_ms"], 99)), spread(runs, "visible_ms", 50),
            cell(percentile(pooled["input_ms"], 50)) if input_probe else "not measured",
            cell(percentile(pooled["kernel_ms"], 50)) if input_probe else "not measured",
            cell(percentile(pooled["write_ms"], 50)),
            cell(percentile(pooled["kernel_ki"], 50), 0), cell(percentile(pooled["writer_ki"], 50), 0),
            cell(percentile(pooled["bytes"], 50), 0), str(superseded),
        ]) + " |")


def summary_superseded(records):
    """The frames that the kernel drew and the terminal got over all the
    classes of one state of a run. A slow terminal moves frames across the
    edges of the classes, so only this sum is exact."""
    sums = {}
    for r in records:
        row = sums.setdefault((r["song"], r["reader"], r["state"]), {}).setdefault(r["run"], [0, 0, set()])
        group = (r["keys"], r["frames"]["presented"], r["frames"]["written"])
        if group not in row[2]:
            row[2].add(group)
            row[0] += r["frames"]["presented"]
            row[1] += r["frames"]["written"]
    print("| Song | Reader | State | Drawn | Written | Superseded of each run |")
    print("| --- | --- | --- | ---: | ---: | --- |")
    for key in sorted(sums):
        runs = sums[key]
        drawn = sum(v[0] for v in runs.values())
        written = sum(v[1] for v in runs.values())
        each = ", ".join(str(runs[run][0] - runs[run][1]) for run in sorted(runs))
        print("| " + " | ".join([*key, str(drawn), str(written), each]) + " |")


def median(values):
    return percentile(values, 50)


def summary_cost(records):
    groups = {}
    for r in records:
        groups.setdefault((r["song"], r["reader"], r["mode"], r["view"]), []).append(r)
    rows = {}
    for key, runs in groups.items():
        secs = runs[0]["secs"]
        rows[key] = {
            "core %": median([r["cpu_ms"] / secs / 10 for r in runs]),
            "kernel %": median([r["threads"].get("kernel", {}).get("cpu_ms", 0) / secs / 10 for r in runs]),
            "writer %": median([r["threads"].get("paw-terminal", {}).get("cpu_ms", 0) / secs / 10 for r in runs]),
            "M instr/s": median([r["instructions_m"] / secs for r in runs]),
            "wakes/s": median([r["wakes"] / secs for r in runs]),
            "kB/s": median([r["bytes"] / secs / 1024 for r in runs]),
            "frames/s": median([r["frames_written"] / secs for r in runs]),
            "drawn/s": median([r["frames_presented"] / secs for r in runs]),
            "RSS MB": median([r["memory_kb"].get("VmRSS", 0) / 1024 for r in runs]),
            "xruns": median([r["xruns"] for r in runs]),
        }
    names = list(next(iter(rows.values())).keys()) if rows else []
    print("| Song | Reader | Mode | View | Runs | " + " | ".join(names) + " | GPU of the terminal |")
    print("| --- | --- | --- | --- | ---: | " + " | ".join("---:" for _ in names) + " | --- |")
    for key in sorted(rows, key=lambda k: (k[0], k[1], COST_MODES.index(k[2]), not k[3])):
        print("| " + " | ".join([key[0], key[1], key[2], "terminal" if key[3] else "headless",
                                 str(len(groups[key]))] + [cell(rows[key][n]) for n in names]) + " | not measured |")
    print()
    print("Each mode with the view, less idle with the view, and less the same mode headless:")
    print()
    print("| Song | Reader | Mode | core % less idle | M instr/s less idle | wakes/s less idle "
          "| core % of the view | M instr/s of the view | wakes/s of the view |")
    print("| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |")
    for key in sorted(rows, key=lambda k: (k[0], k[1], COST_MODES.index(k[2]))):
        song, reader, mode, view = key
        idle, headless = rows.get((song, reader, "idle", True)), rows.get((song, reader, mode, False))
        if not view or idle is None or headless is None:
            continue
        row = rows[key]
        diffs = [row[n] - idle[n] for n in ("core %", "M instr/s", "wakes/s")]
        diffs += [row[n] - headless[n] for n in ("core %", "M instr/s", "wakes/s")]
        print("| " + " | ".join([song, reader, mode] + [cell(d) for d in diffs]) + " |")


def summary(paths):
    records = [json.loads(line) for path in paths for line in open(path) if line.strip()]
    for pin in (r for r in records if r["bench"] == "pins"):
        print(f"- run {pin['run']}, {pin['scenario']}, {pin['song']}, {pin['reader']}: revision {pin['revision']}"
              f"{' (changed files)' if pin['dirty'] else ''}, {pin['cpu']}, cores {pin['cores'][0]} to "
              f"{pin['cores'][-1]}, audio {pin['audio']}, load {pin['load1']}")
    print()
    summary_keys([r for r in records if r["bench"] == "keys"])
    print()
    summary_superseded([r for r in records if r["bench"] == "keys"])
    print()
    summary_cost([r for r in records if r["bench"] == "cost"])


def parse(argv):
    o = Opts()
    o.scenario = argv[0] if argv else "keys"
    o.paw = None
    o.out = os.path.join(os.environ.get("BENCH_TMP", "/tmp/paw-bench"), "response")
    o.song = "large"
    o.samples = 200
    o.reader_name = "fast"
    o.per_second = None
    o.secs = 30.0
    o.run = 1
    o.only = None
    o.cols, o.rows = 187, 56
    o.wrap = []
    i = 1
    while i < len(argv):
        a, v = argv[i], argv[i + 1] if i + 1 < len(argv) else None
        if a == "--paw": o.paw = v
        elif a == "--out": o.out = v
        elif a == "--song": o.song = v
        elif a == "--samples": o.samples = int(v)
        elif a == "--reader": o.reader_name = v
        elif a == "--secs": o.secs = float(v)
        elif a == "--run": o.run = int(v)
        elif a == "--only": o.only = v.split(",")
        else:
            sys.exit(f"unknown option {a}\n{__doc__}")
        i += 2
    if o.song not in SONGS:
        sys.exit(f"no song {o.song}: large or small")
    if o.reader_name.startswith("slow"):
        o.per_second = int(o.reader_name.split(":", 1)[1]) if ":" in o.reader_name else 16384
    elif o.reader_name != "fast":
        sys.exit("--reader fast or slow[:BYTES]")
    o.paw = os.path.abspath(o.paw or os.path.join(REPO, "target/release/paw"))
    o.label = f"response-{o.song}-{o.run}"
    os.makedirs(o.out, exist_ok=True)
    return o


def main():
    sys.setswitchinterval(1e-4)
    if sys.argv[1:2] == ["summary"]:
        summary(sys.argv[2:])
        return
    opts = parse(sys.argv[1:])
    if opts.scenario == "keys":
        scenario_keys(opts)
    elif opts.scenario == "cost":
        scenario_cost(opts)
    else:
        sys.exit(f"unknown scenario {opts.scenario}\n{__doc__}")


if __name__ == "__main__":
    main()
