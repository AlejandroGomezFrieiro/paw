#!/usr/bin/env python3
"""The instructions in user space of a command and of all its threads.

    icount.py [--out=FILE] CMD [ARGS...]

The count comes from the kernel's counter of retired instructions
(perf_event_open), opened on the child before it runs CMD, with
inheritance to each thread that it starts. The load of the machine does
not change it, so two builds can be compared on a shared machine. The
count goes to stderr, or is added as a line to FILE (for drive.py --wrap,
whose paw writes its stderr to a terminal). It needs
kernel.perf_event_paranoid at 2 or less, and no perf binary. It knows the
number of the system call on x86_64 and aarch64 only. The exit
status is the command's.
"""
import ctypes
import os
import platform
import struct
import sys

SYS_PERF_EVENT_OPEN = {"x86_64": 298, "aarch64": 241}
PERF_TYPE_HARDWARE = 0
PERF_COUNT_HW_INSTRUCTIONS = 1
DISABLED, INHERIT, EXCLUDE_KERNEL, EXCLUDE_HV, ENABLE_ON_EXEC = 0, 1, 5, 6, 12


def attr():
    flags = sum(1 << bit for bit in (DISABLED, INHERIT, EXCLUDE_KERNEL, EXCLUDE_HV, ENABLE_ON_EXEC))
    head = struct.pack("IIQQQQQ", PERF_TYPE_HARDWARE, 128, PERF_COUNT_HW_INSTRUCTIONS, 0, 0, 0, flags)
    return ctypes.create_string_buffer(head + b"\0" * (128 - len(head)), 128)


def main(argv):
    out = None
    if argv and argv[0].startswith("--out="):
        out = argv.pop(0)[len("--out="):]
    if not argv:
        sys.exit(__doc__)
    number = SYS_PERF_EVENT_OPEN.get(platform.machine())
    if number is None:
        sys.exit(f"icount: no number of perf_event_open for {platform.machine()}")
    libc = ctypes.CDLL(None, use_errno=True)
    go_r, go_w = os.pipe()
    pid = os.fork()
    if pid == 0:
        os.close(go_w)
        os.read(go_r, 1)
        os.execvp(argv[0], argv)
    os.close(go_r)
    fd = libc.syscall(number, attr(), pid, -1, -1, 0)
    if fd < 0:
        os.kill(pid, 9)
        sys.exit(f"icount: perf_event_open failed (errno {ctypes.get_errno()})")
    os.write(go_w, b"x")
    _, status = os.waitpid(pid, 0)
    count = struct.unpack("Q", os.read(fd, 8))[0]
    if out:
        with open(out, "a") as f:
            f.write(f"{count}\n")
    else:
        print(f"instructions {count}", file=sys.stderr)
    sys.exit(os.waitstatus_to_exitcode(status))


if __name__ == "__main__":
    main(sys.argv[1:])
