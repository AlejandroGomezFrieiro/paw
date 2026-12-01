#!/usr/bin/env python3
"""A hook of a coding agent before each shell command: Claude Code runs it
(.claude/settings.json, PreToolUse on Bash).

It refuses the commands that the rules of AGENTS.md forbid, before they run.
Each one once cost a run of hours or put the machine under a load that it
could not carry. The refusal goes back to the agent (exit 2) with the rule
and what to run instead. It reads each command of the line (split at ;, &&,
||, |, & and new lines outside quotes), after `nix develop -c`, `rtk`,
`timeout N`, `env`, `nohup`, `setsid` and assignments, so a text that only names a command (an
echo, a quoted pattern, a heredoc of a brief) passes.
"""
import json
import re
import shlex
import sys

RULES = [
    (lambda w: w[:2] == ["cargo", "test"] and "--workspace" in w,
     "`cargo test --workspace` builds a debug paw and starts the whole Lua suite. "
     "Test one crate: `cargo nextest run -p <crate>`. The full suite runs before a push."),
    (lambda w: w[:1] == ["cargo"] and builds_gui(w),
     "The window (crates/paw-gui) is paused: do not build, check or test it (AGENTS.md)."),
    (lambda w: bool(w) and w[0].endswith("tests/tools/loaded.sh"),
     "tests/tools/loaded.sh puts a heavy load on the machine: only the owner starts it."),
    (lambda w: bool(w) and w[0].endswith("tests/tools/e2e.sh"),
     "The end-to-end tests are for CI and the release check: only the owner, or the agent that builds them, runs them."),
    (lambda w: w[:2] == ["cargo", "fmt"] and "--check" not in w,
     "`cargo fmt` rewrites files, and paw is not rustfmt-clean: it once rewrote 158 files of one crate. "
     "Keep the style of the file by hand; `cargo fmt --check -p <crate>` only reads."),
    (lambda w: w[:1] == ["cargo"] and builds_release(w),
     "Release builds are for CI and for bench/. The tests and the GIFs use the dev build, "
     "which tests/tools/env.sh builds when it is missing. For the benchmarks, run bench/build.sh."),
]

def builds_gui(words):
    """Whether a cargo command names paw-gui as its package (not with --exclude)."""
    for flag, value in zip(words, words[1:] + [""]):
        if flag in ("-p", "--package") and value == "paw-gui":
            return True
        if flag == "--manifest-path" and "paw-gui" in value:
            return True
        if flag in ("-ppaw-gui", "--package=paw-gui") or flag.startswith("--manifest-path=") and "paw-gui" in flag:
            return True
    return False


RELEASE_PROFILES = {"release", "profiling", "dist", "bench"}


def builds_release(words):
    """Whether a cargo command builds with a release profile."""
    for i, word in enumerate(words):
        if word in ("--release", "-r"):
            return True
        if word == "--profile" and i + 1 < len(words) and words[i + 1] in RELEASE_PROFILES:
            return True
        if word.startswith("--profile=") and word.split("=", 1)[1] in RELEASE_PROFILES:
            return True
    return False


ASSIGNMENT = re.compile(r"[A-Za-z_][A-Za-z0-9_]*=.*")
PREFIXES = {"env", "nice", "nohup", "setsid", "time", "command", "exec", "export"}
RTK_RUNNERS = {"bypass", "err", "test", "summary", "run", "proxy"}
OPERATORS = set(";&|()\n")


def segments(command):
    """The commands of a line as lists of words, split at operators outside quotes."""
    lexer = shlex.shlex(command, posix=True, punctuation_chars=";&|()\n")
    lexer.whitespace = " \t\r"
    lexer.whitespace_split = True
    try:
        tokens = list(lexer)
    except ValueError:
        found = []
        for part in re.split(r"\|\||&&|[;|\n&()]", command):
            try:
                found.append(shlex.split(part, comments=True))
            except ValueError:
                pass
        return found
    found, current = [], []
    for token in tokens:
        if token and set(token) <= OPERATORS:
            found.append(current)
            current = []
        else:
            current.append(token)
    found.append(current)
    return found


def command_words(words):
    """The words of the command that runs, and the assignments on the way to it."""
    assignments = []
    while words:
        head = words[0]
        if ASSIGNMENT.fullmatch(head):
            assignments.append(head)
            words = words[1:]
        elif head in PREFIXES:
            words = words[1:]
        elif head == "timeout" and len(words) > 1:
            words = words[2:]
        elif head == "nix" and words[1:3] == ["develop", "-c"]:
            words = words[3:]
        elif head == "rtk":
            words = words[2:] if words[1:2] and words[1] in RTK_RUNNERS else words[1:]
        elif head in ("sh", "bash") and words[1:2] and not words[1].startswith("-"):
            words = words[1:]
        else:
            break
    return words, assignments


def commands(data):
    """The commands of the hook's input, each as its words and its assignments."""
    command = (data.get("tool_input") or {}).get("command") or ""
    # A heredoc body is text, not commands: drop it.
    command = re.sub(r"<<-?\s*'?\"?(\w+)'?\"?.*?\n.*?\n\1\s*(\n|$)", "\n", command, flags=re.S)
    return [command_words(segment) for segment in segments(command)]


def main():
    for words, _ in commands(json.load(sys.stdin)):
        for refused, why in RULES:
            if refused(words):
                print(f"Refused by the project hook (tools/guard-hook.py): {why}", file=sys.stderr)
                sys.exit(2)
    sys.exit(0)


if __name__ == "__main__":
    main()
