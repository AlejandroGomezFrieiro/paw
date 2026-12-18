#!/usr/bin/env python3
"""Drive paw in a private pseudo-terminal and measure it: the scenarios of
bench/profile.md.

    bench/profile/drive.py <scenario> [options]

Scenarios: startup, idle, idle-armed, keys, play, record, long, heap, repeat
(the keys of --keys, --times times, under the probes: to profile one key),
scope (the keys in a region and in a group of parts, and the cost of a
frame there against a frame of the song), heap (the Lua heap by owner
after the start, with the large project and with none, and after the keys
of `keys`: heap.lua),
scope-keys (the keys of --keys
in the region Verse B of scope, --times rounds, each key on its own), and
layers (the instructions and the kB of Lua of each layer of the kernel
thread, for a list of keys and for playback: layers.lua),
and hot (the keys that still run Lua, each warm: instructions, the share of
the interpreter in the Lua, and the traces that LuaJIT stopped, with the
reason and place of each).

paw runs with --clean --no-plugins --audio null, its XDG_* folders and HOME
in a scratch folder, and a control socket of its own. The driver plays the
terminal: it answers the terminal probe, writes the keys and reads what paw
draws. A frame is what paw sends between the start and the end of a
synchronized update (modes 2026 h and l).

What it measures:
  - processor time of each thread of paw, from /proc/<pid>/task/<tid>/schedstat
    (nanoseconds on the processor; independent of the clock's tick);
  - frames, and bytes written to the terminal, per frame and per second;
  - resident memory (VmRSS, VmHWM) and the Lua heap (collectgarbage);
  - per key: the time from the key to the end of the first frame after it
    and to the last frame before the screen is quiet, the bytes of those
    frames, and the processor time of the kernel thread.

Each scenario prints one JSON line per measurement to stdout and appends it
to <out>/results.jsonl.

Options (all optional):
  --paw PATH       the binary (default target/release/paw, or
                   target/profiling/paw when it is newer)
  --out DIR        where results and scratch go (default
                   $BENCH_TMP/profile, BENCH_TMP default /tmp/paw-bench)
  --project DIR    the project to open (default: made by project.lua in
                   <out>/project, 64 parts, 2 000 clips, 50 000 notes)
  --empty          open no project
  --size COLSxROWS the terminal (default 187x56)
  --secs N         the length of idle, play, record (default 60) and long
                   (default 600)
  --wrap CMD       run paw under this command, split on spaces (heaptrack,
                   valgrind); the measured process is still paw itself
  --perf SECS      while playing or idle, also `perf stat` the process for
                   SECS seconds (instructions per thread)
  --record SECS    while playing or idle, also `perf record` it (dwarf call
                   graphs) for SECS seconds and write a flamegraph SVG
  --luaprof        while playing or idle, also run LuaJIT's profiler in the
                   kernel and write a flamegraph of the Lua functions; in
                   keys and scope, profile the first time of each key by
                   itself
  --vmstates       keys and scope: `perf record` the kernel thread during the first
                   time of each key, and give the share of the samples in
                   LuaJIT's trace compiler, interpreter, compiled traces and
                   garbage collector; unlike --luaprof (whose start and stop
                   flush all compiled traces), it does not change the JIT;
                   needs perf and libluajit.a of the build (or $LIBLUAJIT)
  --counters       keys and scope: `perf stat` the kernel thread over the
                   first time of each key: its instructions and cycles in
                   user space (the instructions do not change with the
                   load of the machine), and for a key that repeats the
                   median of the times after the first (`counters_warm`);
                   scope-keys: the median of each key over the rounds
                   after the first (`counters_warm`); layers: `perf stat` the thread
                   of the terminal over each key; needs perf
  --alloc          keys and scope: the kB of Lua that the first time of
                   each key allocates (`lua_alloc_kb`), from the count of
                   the allocator of the kernel, with the collector on: a
                   count that the load does not change
  --collect        scope: a full cycle of the garbage collector before each
                   key, outside the measurement, so that no key pays for
                   the garbage of the keys before it
  --label TEXT     a label for the results and file names
  --reps N         repetitions of startup and of each moving key (default 5)
  --keys K1,K2     repeat and scope-keys: the keys, comma-separated, with
                   Python escapes
  --times N        repeat and scope-keys: how many rounds (default 20);
                   repeat also gives the time from each key to its first
                   frame (median, min, max)
  --setup LUA      Lua run in the kernel after the start, before measuring
  --after LUA      scope-keys: Lua run in the kernel in the scope, before
                   the keys (the parts are in their places by then)
  --only NAMES     hot: only the keys of HOT_KEYS with these names,
                   comma-separated (j,x,dd,p,P,u after x,C-r)
  --budget MS      paw.opt.budget_ms (default 5, 0 is off): each callback
                   that takes longer is named once; keys lists them with
                   the key that ran them ("slow": name, times, last ms),
                   repeat at the end
"""

import json
import os
import re
import pty
import shutil
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import termios
import fcntl
import glob
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))

SYNC_START = b"\x1b[?2026h"
SYNC_END = b"\x1b[?2026l"


def now_ms():
    return time.monotonic_ns() / 1e6


class Screen:
    """What paw writes to its terminal, read on a thread: frames and bytes."""

    def __init__(self, fd):
        self.fd = fd
        self.lock = threading.Condition()
        self.total = 0
        # (time the frame ended in ms, bytes from its start to its end)
        self.frames = []
        self.frame_bytes = 0
        self.in_frame = False
        self.last_byte = now_ms()
        self.tail = b""
        self.answered = 0
        self.closed = False
        self.keep = bytearray()
        threading.Thread(target=self.read, daemon=True).start()

    def read(self):
        while True:
            try:
                chunk = os.read(self.fd, 1 << 16)
            except OSError:
                chunk = b""
            t = now_ms()
            with self.lock:
                if not chunk:
                    self.closed = True
                    self.lock.notify_all()
                    return
                self.total += len(chunk)
                self.last_byte = t
                if len(self.keep) < 1 << 20:
                    self.keep += chunk
                # The terminal probe ends with DA1 (ESC [ c); answer it so
                # that paw does not wait a second and a half for it.
                buf = self.tail + chunk
                if b"\x1b[c" in buf and self.answered < 1:
                    self.answered += 1
                    os.write(self.fd, b"\x1b[?62;22c")
                # Frames: count the bytes between the markers.
                pos = 0
                start_at = len(self.tail)
                while True:
                    i_s = buf.find(SYNC_START, pos)
                    i_e = buf.find(SYNC_END, pos)
                    if i_s < 0 and i_e < 0:
                        break
                    if i_e < 0 or (0 <= i_s < i_e):
                        if i_s + len(SYNC_START) > start_at:
                            self.in_frame = True
                            self.frame_bytes = 0
                        pos = i_s + len(SYNC_START)
                    else:
                        if i_e + len(SYNC_END) > start_at and self.in_frame:
                            self.frame_bytes += max(0, i_e - max(pos, start_at))
                            self.frames.append((t, self.frame_bytes))
                            self.in_frame = False
                            self.frame_bytes = 0
                        pos = i_e + len(SYNC_END)
                if self.in_frame:
                    self.frame_bytes += len(buf) - max(pos, start_at)
                self.tail = buf[-8:]
                self.lock.notify_all()

    def count(self):
        with self.lock:
            return len(self.frames)

    def wait_frames(self, n, timeout):
        """Wait until there are at least n frames; True if there are."""
        end = time.monotonic() + timeout
        with self.lock:
            while len(self.frames) < n and not self.closed:
                left = end - time.monotonic()
                if left <= 0:
                    return False
                self.lock.wait(left)
            return len(self.frames) >= n

    def wait_quiet(self, quiet_ms, timeout):
        """Wait until nothing was written for quiet_ms."""
        end = now_ms() + timeout * 1000
        while now_ms() < end:
            with self.lock:
                idle = now_ms() - self.last_byte
            if idle >= quiet_ms:
                return True
            time.sleep(min(quiet_ms - idle, 50) / 1000)
        return False


class Paw:
    def __init__(self, opts, project, extra_args=(), env_extra=None, screen=Screen):
        self.opts = opts
        self.run = tempfile.mkdtemp(prefix="paw-prof.", dir=os.environ.get("TMPDIR", "/tmp"))
        os.chmod(self.run, 0o700)
        self.sock_path = os.path.join(self.run, "s")
        xdg = os.path.join(opts.out, "xdg", opts.label)
        shutil.rmtree(xdg, ignore_errors=True)
        for d in ("state", "cache", "config", "data"):
            os.makedirs(os.path.join(xdg, d))
        env = {
            "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
            "TERM": "xterm-256color",
            "HOME": xdg,
            "XDG_STATE_HOME": xdg + "/state",
            "XDG_CACHE_HOME": xdg + "/cache",
            "XDG_CONFIG_HOME": xdg + "/config",
            "XDG_DATA_HOME": xdg + "/data",
            "XDG_RUNTIME_DIR": self.run,
            "DBUS_SESSION_BUS_ADDRESS": "unix:path=/nonexistent/bus",
            "LANG": "C.UTF-8",
        }
        # PAW_RUNTIME: the Lua of a checkout (tools/dev-runtime.sh); LD_PRELOAD:
        # another allocator, for example.
        for k in ("LD_LIBRARY_PATH", "LUA_PATH", "LUA_CPATH", "PAW_RUNTIME", "LD_PRELOAD"):
            if k in os.environ:
                env[k] = os.environ[k]
        env.update(env_extra or {})
        argv = opts.wrap + [opts.paw, "--clean", "--no-plugins", "--audio", "null", "--listen", self.sock_path]
        argv += list(extra_args)
        if project:
            argv.append(project)
        cols, rows = opts.cols, opts.rows
        self.t0 = now_ms()
        pid, fd = pty.fork()
        if pid == 0:
            fcntl.ioctl(0, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, cols * 8, rows * 16))
            # "Here" for the file picker: the project folder.
            os.chdir(project or opts.out)
            os.execvpe(argv[0], argv, env)
        self.child = pid
        self.fd = fd
        self.screen = screen(fd)
        self.sock = None
        self.ids = 0
        self.pid = None

    # --- the control socket ---
    def connect(self, timeout=60):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            if os.path.exists(self.sock_path):
                try:
                    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
                    s.connect(self.sock_path)
                    self.sock = s
                    self.rfile = s.makefile("rb")
                    self.call("hello", {})
                    self.pid = int(self.eval("local f = io.open('/proc/self/stat'); local s = f:read('*a'); f:close(); return s:match('^%d+')"))
                    return
                except OSError:
                    pass
            time.sleep(0.02)
        raise RuntimeError("paw's control socket did not open")

    def call(self, method, params):
        self.ids += 1
        mine = self.ids
        self.sock.sendall((json.dumps({"id": mine, "method": method, "params": params}) + "\n").encode())
        while True:
            line = self.rfile.readline()
            if not line:
                raise RuntimeError("paw closed the socket")
            msg = json.loads(line)
            if msg.get("id") == mine:
                if "error" in msg:
                    raise RuntimeError(msg["error"])
                return msg.get("result")

    def eval(self, code, *args):
        return self.call("eval", [code] + list(args))

    # --- the process ---
    def threads(self):
        """{tid: (name, ns on the processor)} of paw's threads."""
        out = {}
        base = f"/proc/{self.pid}/task"
        try:
            tids = os.listdir(base)
        except OSError:
            return out
        for tid in tids:
            try:
                with open(f"{base}/{tid}/comm") as f:
                    name = f.read().strip()
                with open(f"{base}/{tid}/schedstat") as f:
                    ns = int(f.read().split()[0])
                # The main thread is the kernel; others of one name apart.
                if int(tid) == self.pid:
                    name = "kernel"
                elif name == "paw":
                    name = f"paw:{tid}"
                out[int(tid)] = (name, ns)
            except OSError:
                pass
        return out

    def kernel_ns(self):
        try:
            with open(f"/proc/{self.pid}/task/{self.pid}/schedstat") as f:
                return int(f.read().split()[0])
        except OSError:
            return 0

    def memory(self):
        out = {}
        try:
            with open(f"/proc/{self.pid}/status") as f:
                for line in f:
                    k, _, v = line.partition(":")
                    if k in ("VmRSS", "VmHWM", "RssAnon"):
                        out[k] = int(v.split()[0])
        except OSError:
            pass
        return out

    def lua_kb(self):
        return self.eval("return collectgarbage('count')")

    def lua_allocated_kb(self):
        return self.eval("return require('paw.collector').allocated_kb()")

    def key(self, data):
        os.write(self.fd, data)

    def quit(self, timeout=20):
        try:
            if self.sock:
                self.sock.sendall(b'{"id": null, "method": "eval", "params": ["paw.api.quit(0)"]}\n')
        except OSError:
            pass
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            done, _ = os.waitpid(self.child, os.WNOHANG)
            if done:
                break
            time.sleep(0.05)
        else:
            try:
                os.kill(self.child, signal.SIGKILL)
                os.waitpid(self.child, 0)
            except OSError:
                pass
        shutil.rmtree(self.run, ignore_errors=True)


def per_thread(before, after, secs):
    """Processor % of one core per thread name over secs, from two threads()."""
    sums = {}
    for tid, (name, ns) in after.items():
        start = before.get(tid, (name, 0))[1]
        sums[name] = sums.get(name, 0) + (ns - start)
    return {name: round(ns / 1e9 / secs * 100, 2) for name, ns in sorted(sums.items(), key=lambda kv: -kv[1]) if ns > 0}


def emit(opts, record):
    record.setdefault("label", opts.label)
    record["load1"] = float(open("/proc/loadavg").read().split()[0])
    line = json.dumps(record)
    print(line, flush=True)
    with open(os.path.join(opts.out, "results.jsonl"), "a") as f:
        f.write(line + "\n")


# --- LuaJIT's profiler, run in the kernel through the socket ---
LUAPROF_START = r"""
local prof = require('jit.profile')
local folded = {}
_G.__paw_profile = folded
prof.start('fi1', function(th, samples, vmstate)
  local stack = prof.dumpstack(th, 'pF;', -48)
  stack = stack:gsub(';$', ''):gsub('%[builtin#(%d+)%]', 'builtin#%1')
  local key = stack .. ';[' .. vmstate .. ']'
  folded[key] = (folded[key] or 0) + samples
end)
"""

LUAPROF_STOP = r"""
require('jit.profile').stop()
local out = {}
for k, v in pairs(_G.__paw_profile or {}) do out[#out + 1] = k .. ' ' .. v end
_G.__paw_profile = nil
return table.concat(out, '\n')
"""


def flamegraph(folded_path, svg_path, title):
    tool = shutil.which("inferno-flamegraph")
    if not tool:
        return
    with open(folded_path) as src, open(svg_path, "w") as dst:
        subprocess.run([tool, "--title", title, "--width", "1600"], stdin=src, stdout=dst)


class Probes:
    """perf stat, perf record and LuaJIT's profiler around a stretch of work."""

    def __init__(self, opts, paw, what, secs):
        self.opts, self.paw, self.tag = opts, paw, f"{opts.label}-{what}"
        self.procs = []
        if opts.luaprof:
            paw.eval(LUAPROF_START)
        if opts.perf:
            self.procs.append(subprocess.Popen(
                ["perf", "stat", "-x", ",", "--per-thread", "-e",
                 "instructions:u,cycles:u,task-clock,context-switches,page-faults",
                 "-p", str(paw.pid), "-o", self.path("perfstat"), "--", "sleep", str(min(opts.perf, secs))]))
        if opts.record:
            self.procs.append(subprocess.Popen(
                ["perf", "record", "-q", "-e", "cycles:u", "-F", "499", "--call-graph", "dwarf,16384", "--user-callchains",
                 "-p", str(paw.pid), "-o", self.path("perf.data"), "--", "sleep", str(min(opts.record, secs))],
                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
        self.before, self.frames0, self.bytes0 = paw.threads(), paw.screen.count(), paw.screen.total
        self.t0 = time.monotonic()

    def path(self, ext):
        return os.path.join(self.opts.out, f"{self.tag}.{ext}")

    def stop(self):
        opts, paw = self.opts, self.paw
        after, frames1, bytes1 = paw.threads(), paw.screen.count(), paw.screen.total
        elapsed = time.monotonic() - self.t0
        for p in self.procs:
            try:
                p.wait(timeout=300)
            except subprocess.TimeoutExpired:
                p.kill()
        with paw.screen.lock:
            sizes = sorted(b for (t, b) in paw.screen.frames[self.frames0:frames1])
        result = {
            "seconds": round(elapsed, 2),
            "cpu_percent": per_thread(self.before, after, elapsed),
            "frames": frames1 - self.frames0,
            "frames_per_s": round((frames1 - self.frames0) / elapsed, 2),
            "bytes_per_s": round((bytes1 - self.bytes0) / elapsed),
            "bytes_per_frame_p50": sizes[len(sizes) // 2] if sizes else 0,
            "bytes_per_frame_max": sizes[-1] if sizes else 0,
        }
        if opts.luaprof:
            folded = paw.eval(LUAPROF_STOP) or ""
            with open(self.path("lua.folded"), "w") as f:
                f.write(folded + "\n")
            flamegraph(self.path("lua.folded"), self.path("lua.svg"), f"paw kernel, Lua functions: {self.tag}")
            result["lua_folded"] = self.path("lua.folded")
        if opts.record and os.path.exists(self.path("perf.data")) and shutil.which("inferno-collapse-perf"):
            with open(self.path("perf.folded"), "w") as out:
                script = subprocess.Popen(["perf", "script", "-i", self.path("perf.data")],
                                          stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
                subprocess.run(["inferno-collapse-perf", "--all"], stdin=script.stdout, stdout=out)
                script.wait()
            flamegraph(self.path("perf.folded"), self.path("perf.svg"), f"paw, perf: {self.tag}")
            result["perf_folded"] = self.path("perf.folded")
        if opts.perf:
            result["perfstat"] = parse_perfstat(self.path("perfstat"), paw.pid)
        return result


def with_probes(opts, paw, secs, what):
    """Measure paw for secs seconds; perf and the Lua profiler as asked."""
    probes = Probes(opts, paw, what, secs)
    time.sleep(secs)
    return probes.stop()


def parse_perfstat(path, pid=None):
    """{thread: {event: value}} from perf stat -x , --per-thread; the
    thread `pid` is named kernel, the other threads named paw keep their
    number."""
    out = {}
    try:
        lines = open(path).read().splitlines()
    except OSError:
        return out
    for line in lines:
        parts = line.split(",")
        if len(parts) < 4 or line.startswith("#"):
            continue
        thread, value, event = parts[0], parts[1], parts[3]
        try:
            v = float(value)
        except ValueError:
            continue
        if v == 0:
            continue
        name, _, tid = thread.rpartition("-")
        if pid is not None and tid == str(pid):
            name = "kernel"
        elif name == "paw":
            name = thread
        d = out.setdefault(name, {})
        d[event] = d.get(event, 0) + v
    return out


def start(opts, project, extra=(), env_extra=None):
    paw = Paw(opts, project, extra, env_extra)
    if not paw.screen.wait_frames(1, 120):
        tail = bytes(paw.screen.keep[-2000:]).decode("utf-8", "replace")
        paw.quit(2)
        raise RuntimeError("no first frame; the terminal shows:\n" + tail)
    first = paw.screen.frames[0][0] - paw.t0
    paw.connect()
    if opts.budget:
        paw.eval("paw.opt.budget_ms = ...", opts.budget)
    if opts.setup:
        paw.eval(opts.setup)
        paw.screen.wait_quiet(300, 30)
    return paw, first


# --- the keys ---
ESC = b"\x1b"
KEYS = [
    # (name, bytes, setup)  setup: Lua run before (not measured)
    ("j", b"j", None), ("k", b"k", None), ("w", b"w", None), ("b", b"b", None),
    ("l", b"l", None), ("h", b"h", None),
    ("G", b"G", None), ("gg", b"gg", None),
    ("C-d", b"\x04", None), ("C-u", b"\x15", None),
    ("zoom in +", b"+", None), ("zoom out -", b"-", None),
    ("x", b"x", None), ("u", b"u", None),
    ("dd", b"dd", None), ("u", b"u", None),
    ("open piano roll (CR)", b"\r", None), ("j in roll", b"j", None), ("l in roll", b"l", None),
    ("dd in roll", b"dd", None), ("u", b"u", None), ("dd u in roll", b"ddu", None),
    ("x in roll", b"x", None), ("u", b"u", None), ("p in roll", b"p", None), ("u", b"u", None),
    # Two writes: in one, paw joins the Esc to the `:` after it and reads the
    # `q` that is left as the start of a macro.
    ("close (Esc, :q)", [ESC, b":q\r"], None),
    ("mixer <leader>mm", b" mm", None), ("j in mixer", b"j", None), ("mixer off", b" mm", None),
    ("picker <leader>ff", b" ff", None), ("type in picker", b"tra", None), ("picker Esc", ESC, None),
    ("picker <leader>fg", b" fg", None), ("picker Esc", ESC, None),
    (":help CR", b":help\r", None), ("C-d in help", b"\x04", None), ("help :q", b":q\r", None),
    ("search /c17", b"/c17\r", None), ("n next match", b"n", None),
    # Last, so that the keys above measure the same project as before:
    # the notes are on sixteenths, so quarters move most of the 50 000.
    (":%quantize 1/4", b":%quantize 1/4\r", None), ("u", b"u", None),
]


SLOW_LUA = r"""
local out = {}
for _, s in ipairs(paw.limit.slow) do
  out[#out + 1] = string.format("%s\t%d\t%.1f", s.name, s.times, s.last)
end
return table.concat(out, "\n")
"""


def slow_counts(paw):
    """Each callback over the budget so far (paw.limit.slow):
    {name: [times, last ms]}."""
    out = {}
    for line in (paw.eval(SLOW_LUA) or "").split("\n"):
        if line:
            name, times, last = line.rsplit("\t", 2)
            out[name] = [int(times), float(last)]
    return out


def slow_since(paw, before):
    """The callbacks over the budget since `before` (slow_counts):
    [[name, times, last ms], ...]."""
    now = slow_counts(paw)
    return [[name, t - before.get(name, [0])[0], ms] for name, (t, ms) in now.items() if t > before.get(name, [0])[0]]


# Longer than paw waits for the rest of a sequence after a lone Esc
# (15 ms, crates/paw-tui/src/keys.rs), so that each write is its own key.
APART_S = 0.1


def measure_key(paw, name, data, quiet_ms=250):
    """The cost of a key: `data` is the bytes of one write, or a list of
    writes that paw must read apart (Esc, then a command). The processor
    time counts all the writes; the frames are those after the last."""
    k0 = paw.kernel_ns()
    writes = data if isinstance(data, list) else [data]
    for part in writes[:-1]:
        paw.key(part)
        time.sleep(APART_S)
    frames0 = paw.screen.count()
    t0 = now_ms()
    paw.key(writes[-1])
    got = paw.screen.wait_frames(frames0 + 1, 10)
    paw.screen.wait_quiet(quiet_ms, 10)
    k1 = paw.kernel_ns()
    with paw.screen.lock:
        new = paw.screen.frames[frames0:]
    rec = {"key": name, "frames": len(new),
           "kernel_cpu_ms": round((k1 - k0) / 1e6, 2)}
    if got and new:
        rec["first_frame_ms"] = round(new[0][0] - t0, 2)
        rec["last_frame_ms"] = round(new[-1][0] - t0, 2)
        rec["first_frame_bytes"] = new[0][1]
        rec["bytes"] = sum(b for (_, b) in new)
    return rec


def key_reps(opts, paw, name, data, reps):
    """The key `reps` times: the first under the probes of key_probed, the
    others as measure_key measures them. With more than one, the time and
    the bytes are the median of all, and with --counters `counters_warm`
    is the median of the counters of the reps after the first: the first
    has the cold traces of the JIT, and the first key after a message goes
    to Lua."""
    rec = key_probed(opts, paw, name, data)
    recs, warm = [rec], []
    for _ in range(reps - 1):
        counters = Counters(opts, paw) if opts.counters else None
        recs.append(measure_key(paw, name, data))
        if counters:
            warm.append(counters.stop())
    if len(recs) > 1:
        for f in ("first_frame_ms", "kernel_cpu_ms", "bytes"):
            vals = sorted(r.get(f, 0) for r in recs)
            rec[f] = vals[len(vals) // 2]
            rec[f + "_min"] = vals[0]
            rec[f + "_max"] = vals[-1]
        rec["reps"] = len(recs)
    if warm:
        rec["counters_warm"] = {event: sorted(c.get(event, 0) for c in warm)[len(warm) // 2]
                                for event in warm[0]}
    return rec


def scenario_keys(opts, project):
    paw, first = start(opts, project)
    paw.screen.wait_quiet(500, 30)
    # The cursor on the second part, at the start.
    results = []
    reps = opts.reps
    paw.eval(GC_CYCLES_LUA)
    paw.eval(JIT_TRACES_LUA)
    named = slow_counts(paw)
    emit(opts, {"scenario": "keys", "slow_at_start": slow_since(paw, {})})
    for name, data, _ in KEYS:
        # Moves are repeated: a key that changes the project is not.
        repeated = name in ("j", "k", "w", "b", "l", "h", "C-d", "C-u", "j in roll", "l in roll", "dd in roll", "dd u in roll", "x in roll", "p in roll", "j in mixer")
        rec = key_reps(opts, paw, name, data, reps if repeated else 1)
        # The callbacks of this key (and of the timers after it) over the budget.
        slow = slow_since(paw, named)
        named = slow_counts(paw)
        if slow:
            rec["slow"] = slow
        rec["scenario"] = "keys"
        emit(opts, rec)
        results.append(rec)
    emit(opts, {"scenario": "keys", "memory_kb": paw.memory(), "lua_kb": round(paw.lua_kb())})
    paw.quit()


# --- the keys in a scope ---
# Regions over the 32 bars of the large project, one inside another, and a
# group of the first 16 parts. Made after the start, so the project file
# and the other scenarios stay as they are.
SCOPE_SETUP = r"""
local r = paw.regions
r.add(0, 32, "Intro")
r.add(32, 32, "Verse")
r.add(32, 16, "Verse A")
r.add(48, 16, "Verse B")
r.add(64, 32, "Chorus")
r.add(96, 32, "End")
local parts = paw.api.part_list()
local members = {}
for i = 1, 16 do members[i] = parts[i] end
paw.groups.make(members, "Strings")
paw.flush()
paw.api.undo_checkpoint()
paw.cursor.set_part(parts[3])
paw.cursor.set_beat(33)
"""

# The keys, in order: each starts where the one before left the window.
# (name, bytes, repeated): a repeated key is a move, measured --reps times.
SCOPE_KEYS = [
    ("znar (enter Verse A)", b"znar", False),
    ("j", b"j", True), ("k", b"k", True), ("w", b"w", True), ("b", b"b", True),
    ("zfar", b"zfar", False), ("zm", b"zm", False), ("zr", b"zr", False),
    ("znn (Strings in Verse A)", b"znn", False), ("zw", b"zw", False),
    ("]z (Verse B)", b"]z", False),
    # The notes of the project are on sixteenths: quarters move most of them.
    (":%quantize 1/4", b":%quantize 1/4\r", False), ("u", b"u", False),
    ("open piano roll (CR)", b"\r", False), ("j in roll", b"j", True),
    ("close (:q)", b":q\r", False),
    ("zW", b"zW", False),
    ("znag (enter Strings)", b"znag", False),
    ("j in group", b"j", True), ("k in group", b"k", True),
    ("zw from group", b"zw", False),
]

# The time of a full frame of the screen after a move, in the kernel: the
# moves alternate so that the window under the cursor draws again.
FRAME_LUA = r"""
local w, h, n = ...
local api, times = paw.api, {}
for i = 1, n do
  paw.keymap.feed(i % 2 == 1 and "j" or "k")
  local t = api.real_ms()
  api.ui_snapshot(w, h)
  times[i] = api.real_ms() - t
end
table.sort(times)
return string.format("%.2f %.2f %.2f", times[math.ceil(n / 2)], times[1], times[n])
"""


def frame_cost(opts, paw, where, rounds=40):
    """A frame of the whole screen in the window's scope: median, smallest
    and largest of `rounds` frames."""
    p50, lo, hi = (float(x) for x in paw.eval(FRAME_LUA, opts.cols, opts.rows, rounds).split())
    paw.screen.wait_quiet(300, 30)
    emit(opts, {"scenario": "scope", "frame": where, "frame_ms": p50, "frame_ms_min": lo, "frame_ms_max": hi,
                "rounds": rounds, "scope": paw.eval("return paw.scope.breadcrumb()")})


# The garbage collector's full cycles since this ran: a proxy whose
# finalizer counts one cycle and makes the next proxy.
GC_CYCLES_LUA = r"""
local cycles = 0
local function arm()
  getmetatable(newproxy(true)).__gc = function() cycles = cycles + 1; arm() end
end
arm()
_G.__paw_gc_cycles = function() return cycles end
"""

# The work of LuaJIT's trace compiler since this ran: the traces that it
# started, compiled and gave up (abort), and the flushes of all traces.
# The counts do not change with the load of the machine.
JIT_TRACES_LUA = r"""
local counts = { start = 0, stop = 0, abort = 0, flush = 0 }
local aborts = {}
local util = require("jit.util")
local function place(func, pc)
  local fi = func and util.funcinfo(func, pc)
  if fi and fi.source then
    return (fi.source:gsub("^@", "")) .. ":" .. tostring(fi.currentline)
  end
  return "?"
end
local function detail(info)
  if type(info) == "function" then
    local fi = util.funcinfo(info)
    if fi.ffid then return "ffid " .. fi.ffid end
    if fi.source then return place(info, 0) end
    return "C function"
  end
  return tostring(info)
end
jit.attach(function(what, tr, func, pc, code, info)
  counts[what] = (counts[what] or 0) + 1
  if what == "abort" then
    local key = tostring(code) .. "\t" .. detail(info) .. "\t" .. place(func, pc)
    aborts[key] = (aborts[key] or 0) + 1
  end
end, "trace")
_G.__paw_jit_traces = function()
  return counts.start, counts.stop, counts.abort, counts.flush
end
_G.__paw_jit_aborts = function()
  local rows = {}
  for key, n in pairs(aborts) do
    rows[#rows + 1] = n .. "\t" .. key
  end
  aborts = {}
  table.sort(rows)
  return table.concat(rows, "\n")
end
"""


# The parts of LuaJIT, by the object file of libluajit.a that defines each
# function. J: the trace compiler (the recorder, the optimizer, the
# assembler, the snapshots and the trace bookkeeping). G: the garbage
# collector and the allocator. I: the interpreter and the rest of LuaJIT,
# but its C API (lj_api.o), which counts with the caller (C). A sample with
# no symbol is in the machine code of a trace (N).
VM_OBJECTS = {"J": ("lj_ir.o", "lj_opt_", "lj_mcode.o", "lj_snap.o", "lj_record.o", "lj_crecord.o",
                    "lj_ffrecord.o", "lj_asm.o", "lj_trace.o", "lj_gdbjit.o"),
              "G": ("lj_gc.o", "lj_alloc.o"),
              "C": ("lj_api.o",)}


def luajit_objects():
    """{function name: VM part} from $LIBLUAJIT, or the newest libluajit.a of
    the build."""
    archives = ([os.environ["LIBLUAJIT"]] if os.environ.get("LIBLUAJIT")
                else glob.glob(os.path.join(REPO, "target/*/build/mlua-sys-*/out/lib/libluajit.a")))
    if not archives:
        sys.exit("--vmstates: no libluajit.a under target/: build paw first")
    out = subprocess.run(["nm", "--defined-only", max(archives, key=os.path.getmtime)],
                         capture_output=True, text=True).stdout
    parts, part = {}, "I"
    for line in out.splitlines():
        if line.endswith(":"):
            obj = line[:-1]
            part = next((p for p, objs in VM_OBJECTS.items() if obj.startswith(objs)), "I")
        elif line.split()[1:2] in (["t"], ["T"]):
            parts[line.split()[2]] = part
    return parts


class Counters:
    """perf stat of the kernel thread over one key: the instructions and
    cycles in user space."""

    def __init__(self, opts, paw):
        self.path = os.path.join(opts.out, f"{opts.label}-counters.csv")
        self.proc = subprocess.Popen(
            ["perf", "stat", "-x", ",", "-e", "instructions:u,cycles:u", "-t", str(paw.pid), "-o", self.path],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(0.3)

    def stop(self):
        """{event: value}"""
        self.proc.send_signal(signal.SIGINT)
        self.proc.wait(timeout=60)
        out = {}
        for line in open(self.path).read().splitlines():
            parts = line.split(",")
            if len(parts) > 3 and not line.startswith("#"):
                try:
                    out[parts[2].split(":")[0]] = int(float(parts[0]))
                except ValueError:
                    pass
        return out


class VmStates:
    """perf record of the kernel thread over one key: the share of the samples
    in each part of LuaJIT (VM_OBJECTS; C is Rust, the C library and the
    C API of LuaJIT)."""

    parts = None

    def __init__(self, opts, paw):
        if VmStates.parts is None:
            VmStates.parts = luajit_objects()
        self.path = os.path.join(opts.out, f"{opts.label}-vm-{len(os.listdir(opts.out))}.perf.data")
        self.proc = subprocess.Popen(
            ["perf", "record", "-q", "-e", "cycles:u", "-F", "5000", "-t", str(paw.pid), "-o", self.path],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(0.3)  # perf attaches before the key

    def stop(self):
        """{part: millions of cycles}: each sample weighs its period."""
        self.proc.send_signal(signal.SIGINT)
        self.proc.wait(timeout=60)
        out = subprocess.run(["perf", "script", "-i", self.path, "-F", "period,ip,sym"],
                             capture_output=True, text=True).stdout
        states = {}
        for line in out.splitlines():
            fields = line.split(None, 2)
            if len(fields) < 2:
                continue
            sym = fields[2].strip() if len(fields) > 2 else "[unknown]"
            part = "N" if sym == "[unknown]" else VmStates.parts.get(sym, "C")
            states[part] = states.get(part, 0) + int(fields[0])
        return {part: round(cycles / 1e6, 2) for part, cycles in states.items()}


def key_probed(opts, paw, name, data):
    """measure_key, with the garbage collector's full cycles, the traces
    of the JIT compiler and the Lua heap after the key; with --luaprof the
    profile of this key alone: its folded stacks in a file, and the share
    of the samples in each state of the VM (N compiled, I interpreted, C in
    C, G the garbage collector, J the trace compiler); with --vmstates the
    cycles in each part of LuaJIT (VmStates)."""
    if opts.collect:
        paw.eval("collectgarbage()")
    if opts.alloc:
        kb0 = paw.lua_allocated_kb()
    gc0 = paw.eval("return __paw_gc_cycles()")
    jit0 = paw.eval("return {__paw_jit_traces()}")
    paw.eval("return __paw_jit_aborts()")
    if opts.luaprof:
        paw.eval(LUAPROF_START)
    vm = VmStates(opts, paw) if opts.vmstates else None
    counters = Counters(opts, paw) if opts.counters else None
    rec = measure_key(paw, name, data)
    if opts.alloc:
        rec["lua_alloc_kb"] = round(paw.lua_allocated_kb() - kb0)
    if counters:
        rec["counters"] = counters.stop()
    if vm:
        rec["vm_states"] = vm.stop()
    if opts.luaprof:
        folded = paw.eval(LUAPROF_STOP) or ""
        path = os.path.join(opts.out, f"{opts.label}-scope-{len(os.listdir(opts.out))}.lua.folded")
        with open(path, "w") as f:
            f.write(folded + "\n")
        states, total = {}, 0
        for line in folded.split("\n"):
            if line:
                stack, n = line.rsplit(" ", 1)
                state = stack[stack.rfind("[") + 1:-1]
                states[state] = states.get(state, 0) + int(n)
                total += int(n)
        rec["lua_samples"] = total
        rec["lua_states"] = states
        rec["lua_folded"] = path
    rec["gc_cycles"] = paw.eval("return __paw_gc_cycles()") - gc0
    jit1 = paw.eval("return {__paw_jit_traces()}")
    rec["traces"] = dict(zip(("started", "compiled", "aborted", "flushes"),
                             (b - a for a, b in zip(jit0, jit1))))
    rec["aborts"] = parse_aborts(paw.eval("return __paw_jit_aborts()"))
    rec["lua_kb"] = round(paw.lua_kb())
    return rec


def trace_errors():
    """(reasons, names of the fast functions) from jit/vmdef.lua of the
    newest LuaJIT build under target/ ($LIBLUAJIT's folder has no vmdef)."""
    files = glob.glob(os.path.join(REPO, "target/*/build/mlua-sys-*/out/luajit-build/src/jit/vmdef.lua"))
    text = open(max(files, key=os.path.getmtime)).read() if files else ""
    block = re.search(r"traceerr = \{(.*?)\n\}", text, re.S)
    reasons = re.findall(r'"([^"]*)"', block.group(1)) if block else []
    names = re.search(r'ffnames = \{(.*?)\n\}', text, re.S)
    return reasons, re.findall(r'"([^"]*)"', names.group(1)) if names else []


def parse_aborts(text):
    """{"reason (detail) @ file:line": count} from __paw_jit_aborts."""
    reasons, names = trace_errors()
    out = {}
    for line in (text or "").split("\n"):
        if not line:
            continue
        n, code, info, where = line.split("\t", 3)
        why = reasons[int(code)] if code.isdigit() and int(code) < len(reasons) else f"code {code}"
        if info.startswith("ffid "):
            ffid = int(info[5:])
            info = names[ffid] if ffid < len(names) else info
        why = why.replace("%s", info).replace("%d", info) if "%" in why else f"{why} ({info})"
        out[f"{why} @ {where}"] = int(n)
    return out


def scenario_scope(opts, project):
    paw, first = start(opts, project)
    paw.eval(SCOPE_SETUP)
    paw.eval(GC_CYCLES_LUA)
    paw.eval(JIT_TRACES_LUA)
    paw.screen.wait_quiet(500, 30)
    frame_cost(opts, paw, "song")
    named = slow_counts(paw)
    for name, data, repeated in SCOPE_KEYS:
        rec = key_reps(opts, paw, name, data, opts.reps if repeated else 1)
        slow = slow_since(paw, named)
        named = slow_counts(paw)
        if slow:
            rec["slow"] = slow
        rec["scenario"] = "scope"
        rec["scope"] = paw.eval("return paw.scope.breadcrumb()")
        emit(opts, rec)
        # The frames of a region and of a group, once the window is in each.
        if name.startswith("znar"):
            frame_cost(opts, paw, "region")
        elif name.startswith("znag"):
            frame_cost(opts, paw, "group")
    paw.quit()


# Why the painter of the kernel declined the arrange window at the last
# frame, or nil when it drew its rows.
KERNEL_DECLINED = r"""
for _, win in ipairs(paw.layout.windows(paw.ui.layout)) do
  local declined = win.view == "arrange" and paw.ui.instance_of(win).kernel_declined
  if declined then return declined end
end
"""


def scenario_scope_keys(opts, project):
    """The keys of --keys (as `repeat` takes them), --times rounds, in the
    scope Song › Verse B of `scope`: each key on its own, measured as
    `keys` measures one. For a key that changes the project, give the key
    that takes the change back after it (`:%quantize 1/4\\r,u`)."""
    paw, first = start(opts, project)
    paw.eval(SCOPE_SETUP + '\npaw.keymap.feed("znar")\npaw.keymap.feed("]z")')
    if opts.after:
        paw.eval(opts.after)
    paw.screen.wait_quiet(500, 30)
    names = opts.keys.split(",")
    keys = [k.encode().decode("unicode_escape").encode("latin-1") for k in names]
    recs = {name: [] for name in names}
    warm = {name: [] for name in names}
    named = slow_counts(paw)
    for round_ in range(opts.times):
        for name, k in zip(names, keys):
            counters = Counters(opts, paw) if opts.counters and round_ > 0 else None
            recs[name].append(measure_key(paw, name, k))
            if counters:
                warm[name].append(counters.stop())
    for name in names:
        rec = {"scenario": "scope-keys", "key": name, "times": opts.times,
               "scope": paw.eval("return paw.scope.breadcrumb()"),
               "kernel_declined": paw.eval(KERNEL_DECLINED)}
        vals = sorted(r["kernel_cpu_ms"] for r in recs[name])
        rec["kernel_cpu_ms"], rec["kernel_cpu_ms_min"], rec["kernel_cpu_ms_max"] = (
            vals[len(vals) // 2], vals[0], vals[-1])
        if warm[name]:
            rec["counters_warm"] = {event: sorted(c.get(event, 0) for c in warm[name])[len(warm[name]) // 2]
                                    for event in warm[name][0]}
        emit(opts, rec)
    if opts.budget:
        emit(opts, {"scenario": "scope-keys", "slow": slow_since(paw, named)})
    paw.quit()


def scenario_heap(opts, project):
    """The Lua heap by owner (heap.lua) after the start, with no project and
    with the large project, and the resident memory and the size of the
    undo history in the kernel."""
    census = open(os.path.join(HERE, "heap.lua")).read()

    def measure(paw, what):
        paw.eval("paw.opt.lua_limit = 0")
        result = json.loads(paw.eval(census, 2))
        emit(opts, {"scenario": "heap", "what": what, "memory_kb": paw.memory(),
                    "undo_bytes": paw.eval("return paw.api.undo_tree().bytes"), **result})

    for proj, what in ((None, "empty"), (project, "large project")):
        paw, first = start(opts, proj)
        paw.screen.wait_quiet(1000, 60)
        measure(paw, what)
        if proj:
            for name, data, _ in KEYS:
                measure_key(paw, name, data)
            paw.screen.wait_quiet(1000, 60)
            measure(paw, "large project, after the keys")
        paw.quit()


def scenario_startup(opts, project):
    # Empty, then the large project.
    for proj, what in ((None, "empty"), (project, "large project")):
        times = []
        for _ in range(opts.reps):
            paw, first = start(opts, proj)
            paw.screen.wait_quiet(300, 30)
            mem, lua = paw.memory(), paw.lua_kb()
            times.append(first)
            paw.quit()
        times.sort()
        emit(opts, {"scenario": "startup", "what": what, "first_frame_ms": round(times[len(times) // 2], 1),
                    "min_ms": round(times[0], 1), "max_ms": round(times[-1], 1), "reps": len(times),
                    "memory_kb": mem, "lua_kb": round(lua)})


def scenario_idle(opts, project, armed=False):
    paw, first = start(opts, project)
    if armed:
        # A part armed on the null backend's test input: meters move with it.
        paw.eval("paw.api.engine_restart({ backend = 'null', test_input = { frequency = 440, level = -12, channels = 2 } })")
        paw.eval("local id = paw.api.part_list()[1]; paw.api.part_set(id, { input = '1', armed = true })")
    paw.screen.wait_quiet(2000, 10)
    mem0 = paw.memory()
    res = with_probes(opts, paw, opts.secs, "idle-armed" if armed else "idle")
    res.update({"scenario": "idle-armed" if armed else "idle", "memory_kb_before": mem0, "memory_kb": paw.memory(),
                "lua_kb": round(paw.lua_kb())})
    emit(opts, res)
    paw.quit()


LAYER_KEYS = [
    ("j", b"j", True), ("k", b"k", True), ("w", b"w", True), ("b", b"b", True),
    ("G", b"G", False), ("gg", b"gg", False), ("G again", b"G", False), ("gg again", b"gg", False),
    ("zl", b"zl", True), ("zh", b"zh", True), ("zi", b"zi", False), ("zo", b"zo", False),
    ("x", b"x", False), ("u", b"u", False), ("dd", b"dd", False), ("u", b"u", False),
    ("open piano roll (CR)", b"\r", False), ("j in roll", b"j", True),
    (":curve.open lane", b":curve.open lane\r", False), ("l in a lane", b"l", True), ("h in a lane", b"h", True),
    ("close (Esc, :q)", [ESC, b":q\r"], False),
    (":%quantize 1/4", b":%quantize 1/4\r", False), ("u", b"u", False),
    (":set ascii", b":set ascii\r", False), (":set noascii", b":set noascii\r", False),
]


def parse_layers(text):
    """{bucket: [instructions, kB, calls]} from __layers_stop."""
    out = {}
    for line in (text or "").split("\n"):
        name, i, k, c = line.rsplit(" ", 3)
        out[name] = [int(i), float(k), int(c)]
    return out


def median_layers(runs):
    """The median of each bucket over runs (a bucket a run lacks is 0)."""
    names = set()
    for r in runs:
        names.update(r)
    out = {}
    for name in names:
        cols = [sorted(r.get(name, [0, 0, 0])[i] for r in runs) for i in range(3)]
        out[name] = [col[len(col) // 2] for col in cols]
    return out


def writer_tid(paw):
    for tid, (name, _) in paw.threads().items():
        if name == "paw-terminal":
            return tid
    return None


class WriterCounter:
    """perf stat of the thread that diffs the grid and writes the terminal."""

    def __init__(self, opts, tid):
        self.path = os.path.join(opts.out, f"{opts.label}-writer.csv")
        self.proc = subprocess.Popen(
            ["perf", "stat", "-x", ",", "-e", "instructions:u", "-t", str(tid), "-o", self.path],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) if tid else None
        time.sleep(0.3)

    def stop(self):
        if not self.proc:
            return None
        self.proc.send_signal(signal.SIGINT)
        self.proc.wait(timeout=60)
        for line in open(self.path).read().splitlines():
            parts = line.split(",")
            if len(parts) > 3 and not line.startswith("#") and parts[2].startswith("instructions"):
                try:
                    return int(float(parts[0]))
                except ValueError:
                    return None
        return None


def layers_key(opts, paw, name, data, writer):
    paw.eval("__layers_start()")
    counter = WriterCounter(opts, writer) if opts.counters else None
    rec = measure_key(paw, name, data)
    layers = parse_layers(paw.eval("return __layers_stop()"))
    if counter:
        rec["writer_instructions"] = counter.stop()
    rec["layers"] = layers
    return rec


def scenario_layers(opts, project):
    """The work of each key and of a playing frame by layer: the probe
    layers.lua, which the scenario loads after --setup. The kB are what
    each layer allocates. With --counters the thread of the terminal is
    counted too (the diff and the write). A key of LAYER_KEYS marked
    repeated is a move: it is pressed once to compile its traces, then
    measured --reps times, and each bucket is the median."""
    paw, first = start(opts, project)
    paw.eval("dofile(...)", os.path.join(HERE, "layers.lua"))
    paw.screen.wait_quiet(500, 30)
    writer = writer_tid(paw)
    emit(opts, {"scenario": "layers", "probe_cost": paw.eval("return __layers_cost()")})
    for name, data, repeated in LAYER_KEYS:
        if repeated:
            measure_key(paw, name, data)
            runs = [layers_key(opts, paw, name, data, writer) for _ in range(opts.reps)]
            rec = runs[0]
            rec["layers"] = median_layers([r["layers"] for r in runs])
            ws = sorted(r.get("writer_instructions") or 0 for r in runs)
            rec["writer_instructions"] = ws[len(ws) // 2]
            rec["reps"] = len(runs)
        else:
            rec = layers_key(opts, paw, name, data, writer)
        rec["scenario"] = "layers"
        emit(opts, rec)
    paw.eval("paw.api.transport_set('loop_enabled', true); paw.api.transport_play()")
    time.sleep(2)
    frames0 = paw.eval("return paw.api.ui_frames()")
    paw.eval("__layers_start()")
    counter = WriterCounter(opts, writer) if opts.counters else None
    time.sleep(opts.secs)
    layers = parse_layers(paw.eval("return __layers_stop()"))
    frames1 = paw.eval("return paw.api.ui_frames()")
    rec = {"scenario": "layers", "key": "playing", "secs": opts.secs, "layers": layers,
           "kernel_frames": {k: frames1[k] - frames0[k] for k in frames1}}
    if counter:
        rec["writer_instructions"] = counter.stop()
    emit(opts, rec)
    paw.eval("paw.api.transport_stop()")
    paw.quit()


def scenario_play(opts, project, record=False):
    paw, first = start(opts, project)
    paw.screen.wait_quiet(500, 30)
    what = "record" if record else "play"
    if record:
        paw.eval("paw.api.engine_restart({ backend = 'null', test_input = { frequency = 440, level = -12, channels = 2 } })")
        paw.eval("local id = paw.api.part_add({ name = 'Take' }); paw.api.part_set(id, { input = '1', armed = true }); paw.flush()")
        paw.eval("paw.api.transport_set('loop_enabled', false)")
        paw.eval("paw.commands.exec('transport.record')")
    else:
        paw.eval("paw.api.transport_set('loop_enabled', true); paw.api.transport_play()")
    time.sleep(2)
    mem0, lua0 = paw.memory(), paw.lua_kb()
    frames0 = paw.eval("return paw.api.ui_frames()")
    res = with_probes(opts, paw, opts.secs, what)
    frames1 = paw.eval("return paw.api.ui_frames()")
    res.update({"scenario": what, "memory_kb_before": mem0, "memory_kb": paw.memory(), "lua_kb_before": round(lua0),
                "lua_kb": round(paw.lua_kb()),
                "kernel_frames": {k: frames1[k] - frames0[k] for k in frames1},
                "playing": paw.eval("return paw.api.transport_get().playing"),
                "recording": paw.eval("return paw.api.transport_get().recording")})
    emit(opts, res)
    paw.eval("paw.api.transport_stop()")
    paw.quit()


LONG_KEYS = [b"j", b"j", b"w", b"w", b"x", b"u", b"k", b"b", b"\r", b"j", b"l", ESC + b":q\r",
             b" mm", b"j", b" mm", b"dd", b"u", b"+", b"-", b" ", b" "]


def scenario_long(opts, project):
    paw, first = start(opts, project)
    paw.screen.wait_quiet(500, 30)
    t_end = time.monotonic() + opts.secs
    rounds = 0
    samples = []
    t_start = time.monotonic()
    before = paw.threads()
    while time.monotonic() < t_end:
        for k in LONG_KEYS:
            paw.key(k)
            time.sleep(0.15)
        # Play for a moment every round.
        paw.eval("paw.api.transport_play()")
        time.sleep(1.5)
        paw.eval("paw.api.transport_stop()")
        rounds += 1
        if rounds % 5 == 1:
            mem = paw.memory()
            samples.append({"t": round(time.monotonic() - t_start), "rss_kb": mem.get("VmRSS"),
                            "lua_kb": round(paw.lua_kb())})
            print(json.dumps(samples[-1]), file=sys.stderr, flush=True)
    after = paw.threads()
    # The heap after a full collection: what is really kept.
    paw.eval("collectgarbage(); collectgarbage()")
    mem = paw.memory()
    emit(opts, {"scenario": "long", "rounds": rounds, "samples": samples,
                "cpu_percent": per_thread(before, after, time.monotonic() - t_start),
                "memory_kb": mem, "lua_kb_after_collect": round(paw.lua_kb()),
                "undo_bytes": paw.eval("return paw.api.undo_tree().bytes")})
    paw.quit()


def scenario_repeat(opts, project):
    """The keys of --keys (Python escapes: \\x1b is Esc), --times times, each
    waited for until the screen is quiet, under the probes."""
    paw, first = start(opts, project)
    paw.screen.wait_quiet(500, 30)
    keys = [k.encode().decode("unicode_escape").encode("latin-1") for k in opts.keys.split(",")]
    probes = Probes(opts, paw, "repeat", 3600)
    k0 = paw.kernel_ns()
    t0 = time.monotonic()
    first = {name: [] for name in opts.keys.split(",")}
    for _ in range(opts.times):
        for name, k in zip(opts.keys.split(","), keys):
            n = paw.screen.count()
            t = now_ms()
            paw.key(k)
            if paw.screen.wait_frames(n + 1, 10):
                with paw.screen.lock:
                    first[name].append(paw.screen.frames[n][0] - t)
            paw.screen.wait_quiet(100, 10)
    res = probes.stop()
    if opts.budget:
        res["slow"] = slow_since(paw, {})
    res.update({"scenario": "repeat", "keys": opts.keys, "times": opts.times,
                "kernel_cpu_ms_per_round": round((paw.kernel_ns() - k0) / 1e6 / opts.times, 2),
                "wall_s": round(time.monotonic() - t0, 2)})
    # The time from each key to its first frame: median, smallest, largest.
    for name, vals in first.items():
        if vals:
            vals.sort()
            res["first_frame_ms " + name] = [round(vals[len(vals) // 2], 1), round(vals[0], 1), round(vals[-1], 1)]
    emit(opts, res)
    paw.quit()


# The keys that still run Lua, each in its view. (view, name, prep, press,
# cleanup): prep and cleanup are bytes (or a list of writes) that are not
# measured; press is the key.
HOT_KEYS = [
    ("arrange", "j", None, b"j", b"k"),
    ("arrange", "x", None, b"x", b"u"),
    ("arrange", "dd", None, b"dd", b"u"),
    ("arrange", "p", b"yl", b"p", b"u"),
    ("arrange", "u after x", b"x", b"u", None),
    ("arrange", "C-r", b"xu", b"\x12", b"u"),
    ("arrange", "v", None, b"v", ESC),
    ("arrange", "j in visual", b"v", b"j", ESC),
    ("arrange", "Esc from visual", b"v", ESC, None),
    ("arrange", "V", None, b"V", ESC),
    ("arrange", "P", b"yl", b"P", b"u"),
    ("arrange", "r", None, b"r", ESC),
    ("arrange", "A", None, b"A", ESC),
    ("roll", "u after x", b"x", b"u", None),
    ("roll", "v", None, b"v", ESC),
    ("roll", "j in visual", b"v", b"j", ESC),
    ("roll", "d in visual", b"vj", b"d", b"u"),
    ("roll", "Esc from visual", b"v", ESC, None),
    ("roll", "V", None, b"V", ESC),
    ("roll", "p", b"yw", b"p", b"u"),
    ("roll", "+", None, b"+", b"u"),
    ("roll", "-", None, b"-", b"u"),
    ("roll", "{", None, b"{", b"u"),
    ("roll", "}", None, b"}", b"u"),
    ("roll", "~", None, b"~", b"u"),
    ("roll", "C-a", None, b"\x01", b"u"),
    ("roll", "r", None, b"r", ESC),
    ("roll", "i", None, b"i", ESC),
    ("roll", "o", None, b"o", ESC),
    ("roll", "cw", None, b"cw", ESC),
]
HOT_WARM = 3


def feed(paw, data):
    """Write the bytes of one write, or each write of a list, and wait for a quiet screen."""
    if data is None:
        return
    for part in (data if isinstance(data, list) else [data]):
        paw.key(part)
        time.sleep(APART_S)
        paw.screen.wait_quiet(150, 10)


def sum_states(runs):
    out = {}
    for run in runs:
        for part, mcycles in run.items():
            out[part] = out.get(part, 0) + mcycles
    return out


def scenario_hot(opts, project):
    """Each key of HOT_KEYS that still runs Lua: the first press and the
    median of --reps warm presses (instructions, kB of Lua, the share of the
    interpreter in the Lua of the key: I / (I + N + J + G) of the cycles
    that LuaJIT spends), and the traces that LuaJIT stopped, each with its
    reason and place, and the calls of the kernel into Lua of the last warm
    press (`kernel_calls`: `render_view`, `moved`). A key that changes the
    project is undone after each press."""
    only = opts.only.split(",") if opts.only else None
    unknown = sorted(set(only or ()) - {key[1] for key in HOT_KEYS})
    if unknown:
        sys.exit("drive.py: --only names no key of HOT_KEYS: " + ", ".join(unknown))
    paw, first = start(opts, project)
    paw.screen.wait_quiet(500, 30)
    paw.eval(GC_CYCLES_LUA)
    paw.eval(JIT_TRACES_LUA)
    view = "arrange"
    for what, name, prep, press, cleanup in HOT_KEYS:
        if only and name not in only:
            continue
        if what != view:
            if what == "roll":
                feed(paw, b"\r")
            else:
                feed(paw, [ESC, b":q\r"])
            view = what
        rec = {"scenario": "hot", "view": what, "key": name}
        warm, vms = [], []
        for round_ in range(1 + HOT_WARM + opts.reps):
            feed(paw, prep)
            measured = round_ == 0 or round_ > HOT_WARM
            if measured:
                paw.eval("return __paw_jit_aborts()")
                jit0 = paw.eval("return {__paw_jit_traces()}")
                kb0 = paw.lua_allocated_kb()
                calls0 = paw.eval("return paw.api.kernel_calls()")
                vm = VmStates(opts, paw)
                counters = Counters(opts, paw)
            measure_key(paw, name, press)
            if measured:
                counts = counters.stop()
                states = vm.stop()
                calls1 = paw.eval("return paw.api.kernel_calls()")
                jit1 = paw.eval("return {__paw_jit_traces()}")
                one = {"instructions": counts.get("instructions", 0), "cycles": counts.get("cycles", 0),
                       "lua_alloc_kb": round(paw.lua_allocated_kb() - kb0), "vm_states": states,
                       "traces": dict(zip(("started", "compiled", "aborted", "flushes"),
                                          (b - a for a, b in zip(jit0, jit1)))),
                       "aborts": parse_aborts(paw.eval("return __paw_jit_aborts()")),
                       "kernel_calls": {k: v - calls0.get(k, 0) for k, v in calls1.items() if v != calls0.get(k, 0)}}
                if round_ == 0:
                    rec["first"] = one
                else:
                    warm.append(one)
            feed(paw, cleanup)
        for field in ("instructions", "cycles", "lua_alloc_kb"):
            vals = sorted(w[field] for w in warm)
            rec[field] = vals[len(vals) // 2]
            rec[field + "_min"], rec[field + "_max"] = vals[0], vals[-1]
        rec["vm_states"] = sum_states(w["vm_states"] for w in warm)
        rec["kernel_calls"] = warm[-1]["kernel_calls"]
        rec["traces"] = {k: sum(w["traces"][k] for w in warm) for k in warm[0]["traces"]}
        rec["aborts"] = {}
        for w in warm:
            for where, n in w["aborts"].items():
                rec["aborts"][where] = rec["aborts"].get(where, 0) + n
        emit(opts, rec)
    paw.quit()


class Opts:
    pass


def parse(argv):
    o = Opts()
    o.scenario = argv[0] if argv else "keys"
    o.paw = None
    o.out = os.path.join(os.environ.get("BENCH_TMP", "/tmp/paw-bench"), "profile")
    o.project = None
    o.empty = False
    o.cols, o.rows = 187, 56
    o.secs = None
    o.wrap = []
    o.perf = 0
    o.record = 0
    o.luaprof = False
    o.collect = False
    o.vmstates = False
    o.counters = False
    o.alloc = False
    o.label = None
    o.reps = 5
    o.keys = "j,k"
    o.times = 20
    o.setup = None
    o.after = None
    o.budget = 5
    o.only = None
    i = 1
    while i < len(argv):
        a = argv[i]
        v = argv[i + 1] if i + 1 < len(argv) else None
        if a == "--paw": o.paw = v; i += 1
        elif a == "--out": o.out = v; i += 1
        elif a == "--project": o.project = v; i += 1
        elif a == "--empty": o.empty = True
        elif a == "--size": o.cols, o.rows = (int(x) for x in v.split("x")); i += 1
        elif a == "--secs": o.secs = float(v); i += 1
        elif a == "--wrap": o.wrap = v.split(); i += 1
        elif a == "--perf": o.perf = float(v); i += 1
        elif a == "--record": o.record = float(v); i += 1
        elif a == "--luaprof": o.luaprof = True
        elif a == "--collect": o.collect = True
        elif a == "--vmstates": o.vmstates = True
        elif a == "--counters": o.counters = True
        elif a == "--alloc": o.alloc = True
        elif a == "--label": o.label = v; i += 1
        elif a == "--reps": o.reps = int(v); i += 1
        elif a == "--keys": o.keys = v; i += 1
        elif a == "--times": o.times = int(v); i += 1
        elif a == "--setup": o.setup = v; i += 1
        elif a == "--after": o.after = v; i += 1
        elif a == "--budget": o.budget = float(v); i += 1
        elif a == "--only": o.only = v; i += 1
        else:
            sys.exit(f"unknown option {a}\n{__doc__}")
        i += 1
    if o.paw is None:
        rel = os.path.join(REPO, "target/release/paw")
        prof = os.path.join(REPO, "target/profiling/paw")
        cands = [p for p in (prof, rel) if os.path.exists(p)]
        if not cands:
            sys.exit("build paw first: cargo build --release (or --profile profiling)")
        o.paw = max(cands, key=os.path.getmtime)
    o.paw = os.path.abspath(o.paw)
    if o.secs is None:
        o.secs = 600 if o.scenario == "long" else 60
    o.label = o.label or o.scenario
    os.makedirs(o.out, exist_ok=True)
    return o


def main():
    opts = parse(sys.argv[1:])
    project = None
    if not opts.empty:
        project = opts.project or os.path.join(opts.out, "project")
        if not os.path.exists(os.path.join(project, "project.toml")):
            env = dict(os.environ, XDG_CONFIG_HOME=opts.out + "/gen", XDG_DATA_HOME=opts.out + "/gen",
                       XDG_STATE_HOME=opts.out + "/gen", XDG_CACHE_HOME=opts.out + "/gen")
            subprocess.run([opts.paw, "--clean", "--no-plugins", "-l", os.path.join(HERE, "project.lua"), project],
                           env=env, check=True)
    s = opts.scenario
    if s == "keys":
        scenario_keys(opts, project)
    elif s == "startup":
        scenario_startup(opts, project)
    elif s == "idle":
        scenario_idle(opts, project)
    elif s == "idle-armed":
        scenario_idle(opts, project, armed=True)
    elif s == "play":
        scenario_play(opts, project)
    elif s == "record":
        scenario_play(opts, project, record=True)
    elif s == "long":
        scenario_long(opts, project)
    elif s == "repeat":
        scenario_repeat(opts, project)
    elif s == "hot":
        scenario_hot(opts, project)
    elif s == "scope":
        scenario_scope(opts, project)
    elif s == "heap":
        scenario_heap(opts, project)
    elif s == "scope-keys":
        scenario_scope_keys(opts, project)
    elif s == "layers":
        scenario_layers(opts, project)
    else:
        sys.exit(f"unknown scenario {s}\n{__doc__}")


if __name__ == "__main__":
    main()
