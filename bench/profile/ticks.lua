--- The instructions of a frame of what moves while the song plays, on a
--- screen that the kernel draws itself (the status line and the command
--- line over a view in which nothing moves). `paw.api.ui_ticks` draws the
--- frames on the manual clock. With `--audio step` the engine plays its
--- blocks on the same thread, so the count holds both: the frame and the
--- sound of its time. The count comes from the kernel's counter
--- (perf_event_open on the calling thread), so the load of the machine does
--- not change it.
---   tests/tools/run.sh --clean --no-plugins --clock manual --audio step -l bench/profile/ticks.lua
--- It prints the calls into Lua and their instructions a frame, then
--- `ticks: <frames> frames, <instructions> instructions a frame`. On the
--- manual clock each block of the engine is a turn of its own, so the
--- count holds about three turns a frame at 60 frames a second.
local now = dofile((debug.getinfo(1, "S").source:match("^@(.*/)") or "") .. "counter.lua")

local api = paw.api
local kernel = paw._kernel
local in_lua = {}
for _, name in ipairs({ "close_turn", "status", "timer" }) do
  local fn = kernel[name]
  kernel[name] = function(...)
    local t0 = now()
    local a, b = fn(...)
    in_lua[name] = (in_lua[name] or 0) + now() - t0
    return a, b
  end
end
local part = paw.add_part({ name = "Lead" })
part:add_clip({ start = 0, length = 64, notes = { { pitch = 60, start = 0, length = 1 } } })
paw.ui.view("ticks_still", { still = true, render = function(_, b) b:text(0, 0, "still") end })
paw.layout.restore({ { layout = "ticks_still" } })
paw.transport.play()
api.ui_ticks(60)
local frames = 600
in_lua = {}
local before = now()
local calls = api.ui_ticks(frames)
local spent = now() - before
for name, count in pairs(calls) do
  if count > 0 then
    print(
      string.format(
        "calls %s: %d, %d instructions a frame in Lua",
        name,
        count,
        math.floor((in_lua[name] or 0) / frames)
      )
    )
  end
end
print(
  string.format(
    "ticks: %d frames, %d instructions a frame, %d render_live, %d timer",
    frames,
    math.floor(spent / frames),
    calls.render_live,
    calls.timer
  )
)
api.quit(0)
