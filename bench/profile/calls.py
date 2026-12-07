#!/usr/bin/env python3
"""Count the calls of `paw.api` functions, and where they come from, while
paw plays (or stays idle) in the profile's pseudo-terminal: which Rust
entry points the Lua runtime calls per frame, and from which lines.

    bench/profile/calls.py [--secs N] [--still] [--top N] [drive.py options]
    bench/profile/calls.py --press j,k [--times N] [--top N] [drive.py options]
    bench/profile/calls.py --alloc --press j,k [--times N] [drive.py options]

Each `paw.api` function is wrapped for the measurement; the wrapper's own
cost makes the run slower, so it counts, it does not time. The wrapper
also takes the place of each upvalue that holds an API function (a module
that keeps `local clip_list = api.clip_list`).

With --alloc, the result gives the kB of Lua that each API function
allocates (the tables and strings of its result), and the kB of all Lua,
per key, from the count of the allocator of the kernel
(`paw.api.lua_heap`), with the collector on. The load does not change
these counts.
"""
import os
import sys
import time

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import drive  # noqa: E402

WRAP = r"""
local api = paw.api
_G.__paw_calls = { n = {}, from = {} }
local calls = _G.__paw_calls
_G.__paw_api_saved = {}
local wrapper_of = {}
local lua_heap = api.lua_heap
local function count()
  local _, allocated = lua_heap()
  return allocated / 1024
end
local function settle(kb0, name, ...)
  calls.kb[name] = (calls.kb[name] or 0) + count() - kb0
  return ...
end
calls.kb = {}
for name, fn in pairs(api) do
  if type(fn) == 'function' then
    _G.__paw_api_saved[name] = fn
    local wrapper = function(...)
      calls.n[name] = (calls.n[name] or 0) + 1
      local info = debug.getinfo(2, 'Sl')
      local where = info and (info.short_src .. ':' .. (info.currentline or 0)) or '?'
      local key = name .. ' <- ' .. where
      calls.from[key] = (calls.from[key] or 0) + 1
      return settle(count(), name, fn(...))
    end
    wrapper_of[fn] = wrapper
    api[name] = wrapper
  end
end
local seen, stack = { [settle] = true }, {}
for _, wrapper in pairs(wrapper_of) do seen[wrapper] = true end
for _, m in pairs(package.loaded) do stack[#stack + 1] = m end
_G.__paw_api_upvalues = {}
while #stack > 0 do
  local v = table.remove(stack)
  if (type(v) == 'table' or type(v) == 'function') and not seen[v] and v ~= api then
    seen[v] = true
    if type(v) == 'table' then
      for _, x in next, v do stack[#stack + 1] = x end
    else
      local i = 1
      while true do
        local up, x = debug.getupvalue(v, i)
        if up == nil then break end
        if wrapper_of[x] then
          debug.setupvalue(v, i, wrapper_of[x])
          _G.__paw_api_upvalues[#_G.__paw_api_upvalues + 1] = { v, i, x }
        else
          stack[#stack + 1] = x
        end
        i = i + 1
      end
    end
  end
end
"""

UNWRAP = r"""
for name, fn in pairs(_G.__paw_api_saved) do paw.api[name] = fn end
for _, u in ipairs(_G.__paw_api_upvalues) do debug.setupvalue(u[1], u[2], u[3]) end
local out = {}
for k, v in pairs(_G.__paw_calls.from) do out[#out + 1] = v .. '\t' .. k end
return table.concat(out, '\n')
"""

ALLOC = r"""
local out = {}
for k, v in pairs(_G.__paw_calls.kb) do out[#out + 1] = string.format('%.1f\t%s', v, k) end
return table.concat(out, '\n')
"""

ALLOCATED = r"""
local _, allocated = _G.__paw_api_saved.lua_heap()
return allocated / 1024
"""


def main():
    argv = sys.argv[1:]
    secs, still, top, keys, times, alloc = 10.0, False, 40, None, 10, False
    rest = []
    i = 0
    while i < len(argv):
        if argv[i] == "--secs":
            secs = float(argv[i + 1]); i += 1
        elif argv[i] == "--still":
            still = True
        elif argv[i] == "--press":
            keys = argv[i + 1]; i += 1
        elif argv[i] == "--times":
            times = int(argv[i + 1]); i += 1
        elif argv[i] == "--alloc":
            alloc = True
        elif argv[i] == "--top":
            top = int(argv[i + 1]); i += 1
        else:
            rest.append(argv[i])
        i += 1
    opts = drive.parse(["calls"] + rest)
    project = None if opts.empty else (opts.project or os.path.join(opts.out, "project"))
    paw, _ = drive.start(opts, project)
    paw.screen.wait_quiet(500, 30)
    if not still and not keys:
        paw.eval("paw.api.transport_set('loop_enabled', true); paw.api.transport_play()")
        time.sleep(1)
    frames0 = paw.screen.count()
    paw.eval(WRAP)
    if alloc:
        paw.eval("paw.opt.lua_limit = 0")
        kb0 = paw.eval(ALLOCATED)
    if keys:
        seq = [k.encode().decode("unicode_escape").encode("latin-1") for k in keys.split(",")]
        for _ in range(times):
            for k in seq:
                n = paw.screen.count()
                paw.key(k)
                paw.screen.wait_frames(n + 1, 10)
                paw.screen.wait_quiet(100, 10)
    else:
        time.sleep(secs)
    if alloc:
        kb_all = paw.eval(ALLOCATED) - kb0
        kb_api = paw.eval(ALLOC) or ""
    text = paw.eval(UNWRAP) or ""
    frames = paw.screen.count() - frames0
    paw.quit()
    rows = []
    for line in text.splitlines():
        n, _, key = line.partition("\t")
        rows.append((int(n), key))
    rows.sort(reverse=True)
    if alloc:
        rounds = times if keys else 1
        rows = sorted(((float(v), k) for v, _, k in (line.partition("\t") for line in kb_api.splitlines())), reverse=True)
        in_api = sum(v for v, _ in rows)
        print(f"Lua kB allocated per round of the keys: {kb_all / rounds:.0f}, in API results: {in_api / rounds:.0f}")
        for v, k in rows[:top]:
            print(f"  {v / rounds:9.1f}  {k}")
    print(f"{frames} frames in {secs} s; calls per frame:")
    for n, key in rows[:top]:
        print(f"  {n / max(frames, 1):8.2f}  {key}")


main()
