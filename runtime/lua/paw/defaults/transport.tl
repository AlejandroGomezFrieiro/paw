-- The default commands and keys: transport. Loaded by paw/defaults.tl;
-- like it, it uses nothing but the public `paw` module.
local type Context = paw.command.Context
local type kernel = require("paw.events.kernel")
local type events = require("paw.events")
local type contracts = require("paw.contracts")
local type types = require("paw.types")
local type TempoModule = require("paw.tempo")
local api = paw.api
local messages = require("paw.messages")
local songmaster = require("paw.songmaster")
local util = paw.util
local command = paw.command
local cursor, transport = paw.cursor, paw.transport
local keymap, edit = paw.keymap, paw.edit
local common = require("paw.defaults.common")
local changes = require("paw.changes")
local consts = require("paw.types.consts")
local need_clip = common.need_clip

--- A view that plays from a cursor of its own in a clip.
local record PlayBeat
  play_beat: function(self: PlayBeat): number
end

--- The payload of the `escape` event: a listener that ended something
--- sets `cancelled`.
local record Escaped
  cancelled: boolean
end

-- Where play and record start. `paw.opt.play_from = "cursor"` (the
-- default): from the cursor of the view that has the keys, wherever the
-- playhead is. The cursor never moves by itself, and a stop leaves the
-- playhead where the song stopped. A playhead that the user placed on
-- purpose (`gs`, `gp`, a click on a ruler) stays for the next play, until the
-- cursor moves. `"playhead"` is the old way: play starts from the playhead.
local PIN_EPS = 1e-9
--- The cursor beat at the time the playhead was placed by hand.
local pinned: number

--- The song beat of the cursor of the view with the keys. A view with its
--- own cursor in a clip tells it with `view:play_beat()`, in the time of the
--- window as the cursor is.
local function cursor_beat(): number
  local view = paw.ui.views:get(paw.ui.focused) as PlayBeat
  local beat = view and type(view.play_beat) == "function" and view:play_beat()
  return paw.time.song_beat(beat or cursor.beat)
end
paw.on(
  events.event("playhead.placed") as events.Event<events.Payload>,
  function() pinned = not transport.playing and cursor_beat() or nil end
)
paw.on(kernel.project_loaded, function() pinned = nil end)

--- Put the playhead where a start from a stop begins.
local function place()
  if paw.opt.play_from ~= "cursor" then
    return
  end
  local here, kept = cursor_beat(), pinned
  pinned = nil
  if kept and math.abs(kept - here) < PIN_EPS then
    return
  end
  transport.seek(here)
  pinned = nil
end

command(
  "transport.toggle",
  function()
    if not transport.playing then
      place()
    end
    transport.toggle()
  end,
  {desc = "Play (from the cursor, as `play_from` says) or stop"}
)
command(
  "transport.play",
  function()
    if not transport.playing then
      place()
    end
    transport.play()
  end,
  {desc = "Play from the cursor (`play_from`)"}
)
command("transport.stop", function() transport.stop() end, {desc = "Stop"})
command("transport.start", function() transport.seek(0) end, {desc = "Move the playhead to the start"})
command("transport.to_cursor", function() transport.seek(cursor_beat()) end, {desc = "Move the playhead to the cursor"})
command(
  "transport.play_cursor",
  function() transport.seek(cursor_beat()); transport.play() end,
  {desc = "Play from the cursor"}
)
command("transport.play_playhead", function() transport.play() end, {desc = "Play from the playhead"})
-- `<S-CR>` is the other start: the playhead when play starts at the cursor,
-- the cursor when play starts at the playhead.
command(
  "transport.play_other",
  function()
    if paw.opt.play_from == "cursor" then
      transport.play()
    else
      transport.seek(cursor_beat())
      transport.play()
    end
  end,
  {
    desc = "Play from the playhead (or, with play_from=playhead, from the cursor)",
    key = "<S-CR>",
    mode = {"n", "x"},
    hint = "Play from the playhead (the other start than <Space><Space>)",
  }
)
command(
  "transport.seek",
  function(ctx: Context)
    transport.seek(paw.time.song_beat(paw.time.bar_start(math.tointeger(tonumber(ctx.args[1])) or 1)))
  end,
  {desc = "Move the playhead to a bar: `transport.seek 5`"}
)
--- Set the playback loop to the beats `from` up to `to` of the window, turn
--- looping on and say so. `gl`, `:loop`, and the clip command all come here.
local function set_loop(from: number, to: number, what?: string)
  from, to = paw.time.song_beat(from), paw.time.song_beat(to)
  transport.loop_start, transport.loop_end, transport.loop_enabled = from, to, true
  local text = "loop: " .. paw.ruler.loop_text(from, to, true)
  paw.notify(what and (text .. " (" .. what .. ")") or text)
end

--- Turn looping on or off and say so.
local function switch_loop(on: boolean)
  transport.loop_enabled = on
  if not on then
    return paw.notify("loop: off")
  end
  if transport.loop_end > transport.loop_start then
    return paw.notify("loop: " .. paw.ruler.loop_text(transport.loop_start, transport.loop_end, true))
  end
  paw.notify("loop: on, but no range is set: select time and press gl", "warn")
end

--- A bar that a command names, as a whole number.
local function bar_of(value: contracts.CommandArg): integer
  return math.tointeger(tonumber(value))
end

command(
  "transport.loop",
  function(ctx: Context)
    local from, to = bar_of(ctx.args[1]), bar_of(ctx.args[2])
    if from and to then
      set_loop(paw.time.bar_start(from), paw.time.bar_start(to + 1))
    else
      switch_loop(not transport.loop_enabled)
    end
  end,
  {
    desc = "Turn the playback loop on or off. The playback loop is the stretch of the song that repeats while it plays. `transport.loop 1 4` sets it to bars 1 to 4. It is not `clip.repeat`, which repeats the content of a clip",
    key = "gL",
    mode = {"n", "x"},
    hint = "Turn the playback loop on or off",
  }
)
command(
  "transport.loop_beats",
  function(ctx: Context)
    local from, to = tonumber(ctx.args[1]), tonumber(ctx.args[2])
    if not (from and to) or to <= from then
      return paw.notify("transport.loop_beats needs two beats, the start and the end", "warn")
    end
    local what = ctx.args[3]
    set_loop(from, to, what ~= nil and tostring(what) or nil)
  end,
  {
    desc = "Set the playback loop to beats `from` to `to` and turn looping on: `transport.loop_beats 16 32`. `gl` does it for the selection",
  }
)
command(
  "loop",
  function(ctx: Context)
    local r, word = ctx.range, ctx.args[1]
    if r and r.from and r.to and r.to > r.from then
      set_loop(r.from, r.to)
    elseif word == "off" then
      switch_loop(false)
    elseif word == "on" then
      switch_loop(true)
    elseif word == nil then
      switch_loop(not transport.loop_enabled)
    else
      paw.notify(
        "loop: use `:5,9loop` for bars 5 to 9, `:'<,'>loop`, `:loop on`, `:loop off`, or `:loop` to toggle", "warn"
      )
    end
  end,
  {
    range = true,
    desc = "Set the playback loop to a range and turn looping on: `:5,9loop` (bars 5 to 9), `:'<,'>loop` (the selection). `:loop off` turns it off, `:loop on` turns it on, and `:loop` toggles it",
  }
)
command(
  "transport.loop_clip",
  function()
    local clip = need_clip()
    if not clip then
      return
    end
    local c = clip:get()
    set_loop(c.start, c.start + c.length, "the clip")
  end,
  {desc = "Set the playback loop to the clip under the cursor and turn looping on"}
)
command(
  "transport.record",
  function()
    if transport.recording then
      transport.recording = false
    else
      -- From a stop, the take starts where play starts (`play_from`: the
      -- cursor, or with "playhead" the cursor as before); while the song
      -- plays, it starts where the song is.
      if not transport.playing then
        if paw.opt.play_from == "cursor" then
          place()
        else
          transport.seek(cursor_beat())
        end
      end
      transport.record()
    end
  end,
  {
    desc = "Record armed parts from the cursor (or, while the song plays, from the playhead), or stop recording",
    key = "R",
    hint = "Record from the cursor, or stop recording",
  }
)

--- One field of a part that is true or false, as `api.part_get` reads it alone.
local part_flag = api.part_get as function(id: integer, key: string): boolean

--- Whether a part is armed, read once for each part of one delivery.
local type Armed = function(part: integer): boolean

--- The clip of event `e` when it is a take (its kind, a name that matches)
--- on an armed part, or nil.
local function take_on(e: kernel.Item, kind: string, name: string, armed: Armed): types.Clip
  local ok, c = pcall(api.clip_get, e.id)
  if not ok or c.kind ~= kind or not tostring(c.name):match(name) then
    return
  end
  if not e.part and not armed(c.part) then
    return
  end
  return c
end
-- Sound recorded over sound clips becomes their newest take, in the step
-- that recorded it: the clips under it keep what they played as a take
-- (paw.takes.record_over), and only the new take plays.
local function sound_take(e: kernel.Item, armed: Armed)
  if not take_on(e, "audio", "^take %d+", armed) then
    return
  end
  local step = api.undo_current()
  if paw.takes.record_over(e.id) > 0 then
    api.undo_join(step)
  end
end
-- MIDI overdub (`paw.opt.midi_record = "merge"`): a MIDI take that lands
-- over clips joins its notes into them, in the step that recorded it. A
-- take round a loop stays a clip of takes, for comping. The kernel keeps the
-- option in each take, so that a take of a safety copy merges as its stop
-- would have.
local function send_merge()
  api.record_merge(paw.opt.midi_record == "merge")
end
send_merge()
paw.on(paw.option.changed, send_merge, {names = {"midi_record"}})
local function midi_take(e: kernel.Item, armed: Armed)
  local c = take_on(e, "midi", "^take %d+$", armed)
  if not c then
    return
  end
  local part = e.part or c.part
  if paw.takes.count(e.id) > 1 then
    return
  end
  local from, to = c.start, c.start + c.length
  local over: {integer: boolean} = {[e.id] = true}
  local some = false
  for _, other in ipairs(api.clip_list(part)) do
    if
      other.id ~= e.id and other.kind == "midi" and other.start < to - 1e-9 and other.start + other.length > from + 1e-9
    then
      over[other.id], some = true, true
      from, to = math.min(from, other.start), math.max(to, other.start + other.length)
    end
  end
  if not some then
    return
  end
  local step = api.undo_current()
  edit.arrange.join(part, from, to, over)
  api.undo_join(step)
end
-- The clips added to an armed part are the takes. One that ended before its
-- subproject began joins nothing: it was not played over the clips at the
-- start of the subproject, where it is kept. Nor does one that an extension
-- keeps apart (`paw.takes.keep_apart`). The part comes first,
-- by one field, once for each part of the list: the clips that an undo or
-- a paste adds to a part that is not armed cost no read of the whole clip.
paw.on(
  kernel.changes,
  function(list: kernel.Changes)
    local armed_parts: {integer: boolean} = {}
    local function armed(part: integer): boolean
      if armed_parts[part] == nil then
        local ok, on = pcall(part_flag, part, "armed")
        armed_parts[part] = ok and on == true
      end
      return armed_parts[part]
    end
    for i = 1, changes.count(list) do
      local part = list.part[i]
      if list.name[i] == "clip.added" and (part == consts.NO_ITEM or armed(part)) then
        local e = changes.payload(list, i) as kernel.Item
        local take = api.take_clip(e.id)
        if not take then
          sound_take(e, armed)
          if paw.opt.midi_record == "merge" then
            midi_take(e, armed)
          end
        elseif not take.moved and not take.apart then
          paw.scope.through(
            take.path,
            function()
              sound_take(e, armed)
              if take.merge then
                midi_take(e, armed)
              end
            end
          )
        end
      end
    end
  end
)
command(
  "transport.metronome", function() transport.metronome = not transport.metronome end, {desc = "Toggle the metronome"}
)

-- The count-in is an option (`paw.opt.count_in`, bars) that the kernel is
-- told of: it counts before a take begun with the song stopped.
local function count_in_bars(value: number | string): integer
  return math.floor(util.clamp(math.floor(tonumber(value) or 0), 0, 16))
end
api.transport_set({count_in = count_in_bars(paw.opt.count_in)})
paw.on(
  paw.option.changed,
  function(e: paw.option.Changed)
    if e.name == "count_in" then
      api.transport_set({count_in = count_in_bars(e.value as number)})
    end
  end,
  {names = {"count_in"}}
)
-- The metronome's level, accent and output are options the kernel is told
-- of: `paw.opt.click_level` (dB), `click_accent`, `click_output` (the first
-- output channel of a pair, 0 for with the song).
local click_options = {"click_level", "click_accent", "click_output"}
local function send_click()
  for _, name in ipairs(click_options) do
    local ok, err = pcall(api.transport_set, {[name] = paw.opt[name]} as types.TransportChanges) as (boolean, string)
    if not ok then
      paw.notify(messages.reason(err), "warn")
    end
  end
end
send_click()
paw.on(paw.option.changed, send_click, {names = click_options})
local function click_said(): string
  local o = paw.opt
  return string.format(
    "click at %+g dB, %s, %s",
    o.click_level,
    o.click_accent and "the first beat higher" or "every beat the same",
    o.click_output > 0 and string.format("on outputs %d/%d", o.click_output, o.click_output + 1) or "with the song"
  )
end
local WORDS: {string: boolean} = {
  on = true,
  yes = true,
  ["1"] = true,
  ["true"] = true,
  off = false,
  no = false,
  ["0"] = false,
  ["false"] = false,
}
command(
  "click",
  function(ctx: Context)
    local a = ctx.args
    local level = a.level ~= nil and tonumber(a.level) or nil
    if a.level ~= nil and not level then
      return paw.notify("click: level=-6, in dB", "warn")
    end
    local given_accent = a.accent
    local accent: boolean
    if given_accent is boolean then
      accent = given_accent
    elseif given_accent ~= nil then
      accent = WORDS[tostring(given_accent)]
    end
    if a.accent ~= nil and accent == nil then
      return paw.notify("click: accent=on or accent=off", "warn")
    end
    local given = a.output
    local output: integer
    if given == "song" or given == "mix" or given == "main" then
      output = 0
    elseif given ~= nil then
      output = math.tointeger(tonumber((tostring(given):match("^(%d+)"))))
    end
    if a.output ~= nil and not output then
      return paw.notify("click: output=3 (outputs 3 and 4), or output=song", "warn")
    end
    local ok, err = pcall(
      function()
        if level then
          paw.opt.click_level = level
        end
        if accent ~= nil then
          paw.opt.click_accent = accent
        end
        if output then
          paw.opt.click_output = output
        end
      end
    ) as (boolean, string)
    if not ok then
      return paw.notify(messages.reason(err), "warn")
    end
    paw.notify(click_said())
  end,
  {
    desc = "The metronome's sound: `click level=-6`, `click accent=off`, `click output=3` (outputs 3 and 4, for headphones), `click output=song`; alone, what it is",
  }
)
-- The ports that get the song's clock are an option the kernel is told of:
-- `paw.opt.clock_out`, a list of port names.
paw.option.checks.clock_out = function(value: paw.option.Value): string
  if #(value as {string}) > consts.MAX_CLOCK_PORTS then
    return string.format("a list of up to %d MIDI port names", consts.MAX_CLOCK_PORTS)
  end
end
local function send_clock_out()
  local ports: {string} = {}
  for i, name in ipairs(paw.opt.clock_out or {}) do
    ports[i] = tostring(name)
  end
  local ok, err = pcall(api.transport_set, {clock_out = ports} as types.TransportChanges) as (boolean, string)
  if not ok then
    paw.notify(messages.reason(err), "warn")
  end
end
send_clock_out()
paw.on(paw.option.changed, send_clock_out, {names = {"clock_out"}})
-- The selected part plays the MIDI keyboard while no part is armed
-- (`paw.opt.midi_follows_selection`): the kernel is told which part, and
-- then follows each move of the cursor to another part by itself.
local function send_follow()
  if paw.seats.current ~= 0 then
    return
  end
  api.cursor_follow(paw.opt.midi_follows_selection == true)
  local id = paw.opt.midi_follows_selection and cursor.part_id() or nil
  api.engine_follow(id ~= songmaster.id() and id or nil)
end
paw.on(kernel.project_loaded, send_follow)
paw.on(
  paw.option.changed,
  function(e: paw.option.Changed)
    if e.name == "midi_follows_selection" then
      send_follow()
    end
  end,
  {names = {"midi_follows_selection"}}
)
send_follow()
-- The undo history's limits are options the kernel is told of.
local function send_undo_limits()
  api.undo_limits(paw.opt.undo_steps, math.floor(paw.opt.undo_memory * 1024 * 1024))
end
send_undo_limits()
paw.on(
  paw.option.changed,
  function(e: paw.option.Changed)
    if e.name == "undo_steps" or e.name == "undo_memory" then
      send_undo_limits()
    end
  end,
  {names = {"undo_steps", "undo_memory"}}
)
-- Esc with nothing else to cancel ends what records, as leaving insert mode
-- in Vim keeps the text. During the count-in it calls the take off. While a
-- take records, it stops the song, which ends record mode as `R` does: the
-- take is kept. It never stops a song that does not record. It sets
-- `cancelled`, so no hint follows its message.
paw.on(
  events.event("escape") as events.Event<Escaped>,
  function(e: Escaped)
    local t = api.transport_get()
    if not (t.recording and t.playing) and (t.counting or 0) == 0 then
      return
    end
    transport.stop()
    e.cancelled = true
    if (t.counting or 0) > 0 then
      return paw.notify("recording called off in the count-in: nothing recorded")
    end
    paw.notify(
      t.take and string.format("recording stopped: take %d kept (u removes it)", t.take) or "recording stopped"
    )
  end
)
local last_count = 1
command(
  "countin",
  function(ctx: Context)
    local word = ctx.args[1]
    local bars: integer
    if word == "off" or word == "0" then
      bars = 0
    elseif tonumber(word) then
      bars = count_in_bars(word as number | string)
    elseif word == nil then
      bars = paw.opt.count_in > 0 and 0 or last_count
    else
      return paw.notify("countin: a number of bars, or `off`", "warn")
    end
    if bars > 0 then
      last_count = bars
    end
    paw.opt.count_in = bars
    paw.notify(
      bars > 0 and string.format("count-in: %d bar%s before a take", bars, bars == 1 and "" or "s") or "count-in off"
    )
  end,
  {desc = "Count bars in before recording from a stop: `countin 1`, `countin off`, or toggle"}
)

-- The pre-roll is two options (`paw.opt.pre_roll` bars and
-- `paw.opt.pre_roll_seconds`) that the kernel is told of: a take punched in
-- from a stop starts playing that long before the punch in.
local function pre_roll_values(): integer, number
  return math.floor(util.clamp(math.floor(tonumber(paw.opt.pre_roll) or 0), 0, 16)),
    util.clamp(tonumber(paw.opt.pre_roll_seconds) or 0, 0, 30)
end
local function send_pre_roll()
  local bars, seconds = pre_roll_values()
  api.transport_set({pre_roll = bars})
  api.transport_set({pre_roll_seconds = seconds})
end
send_pre_roll()
paw.on(
  paw.option.changed,
  function(e: paw.option.Changed)
    if e.name == "pre_roll" or e.name == "pre_roll_seconds" then
      send_pre_roll()
    end
  end,
  {names = {"pre_roll", "pre_roll_seconds"}}
)
--- Tell the kernel the ride of touch mode (`paw.opt.touch_ride`, seconds):
--- a control rides while changes come, until none came for that long.
local function send_touch_ride()
  api.transport_set({touch_ride = util.clamp(tonumber(paw.opt.touch_ride) or 2, 0.1, 60)})
end
send_touch_ride()
paw.on(paw.option.changed, send_touch_ride, {names = {"touch_ride"}})

--- The end of a pass of automation says what the pass wrote.
paw.on(
  kernel.automation_pass,
  function(e: kernel.AutomationPass)
    local from, to: string, string
    paw.scope.through(e.path, function() from, to = paw.time.format(e.from), paw.time.format(e.to) end)
    paw.notify(
      string.format(
        "%s pass on %s: %s, %s to %s, %d point%s",
        e.mode,
        api.part_get(e.part).name,
        e.control,
        from,
        to,
        e.points,
        e.points == 1 and "" or "s"
      )
    )
  end
)

local last_pre_roll = 2
command(
  "preroll",
  function(ctx: Context)
    local word = ctx.args[1]
    local bars, seconds: number, number = 0, 0
    if word == "off" or word == "0" then
      bars = 0
    elseif word == nil then
      local now_bars, now_seconds = pre_roll_values()
      bars = (now_bars > 0 or now_seconds > 0) and 0 or last_pre_roll
    elseif tostring(word):match("^%d+%.?%d*s$") then
      seconds = tonumber(tostring(word):sub(1, -2))
    elseif tonumber(word) then
      bars = tonumber(word)
    else
      return paw.notify("preroll: a number of bars, `3s` for seconds, or `off`", "warn")
    end
    if bars > 16 or seconds > 30 then
      return paw.notify("preroll: up to 16 bars or 30 seconds", "warn")
    end
    local whole = math.floor(bars)
    if whole > 0 then
      last_pre_roll = whole
    end
    paw.opt.pre_roll, paw.opt.pre_roll_seconds = whole, seconds
    if whole > 0 then
      paw.notify(string.format("pre-roll: %d bar%s before the punch in", whole, whole == 1 and "" or "s"))
    elseif seconds > 0 then
      paw.notify(string.format("pre-roll: %g seconds before the punch in", seconds))
    else
      paw.notify("pre-roll off")
    end
  end,
  {
    desc = "Play bars (or `3s` seconds) before the punch in when recording from a stop: `preroll 2`, `preroll 3s`, `preroll off`, or toggle",
  }
)

--- Punch in and out: record only between two points while the song plays.
--- The range is kept with the project, as the loop is, in beats of the song.
local function set_punch(from: number, to: number)
  transport.punch_start, transport.punch_end = paw.time.song_beat(from), paw.time.song_beat(to)
  transport.punch_enabled = true
end
--- The beats of the window to punch over, and what they come from.
local function punch_from_selection(): number, number, string
  local sel = paw.selection.extent()
  if sel and sel.kind ~= "line" and sel.c0 and sel.c1 and sel.c1 > sel.c0 then
    return sel.c0, sel.c1, "the selection"
  end
  if transport.loop_end > transport.loop_start then
    return paw.time.local_beat(transport.loop_start), paw.time.local_beat(transport.loop_end), "the loop"
  end
end
local function said_punch()
  local t = api.transport_get()
  if not t.punch_enabled then
    return paw.notify("punch off: recording takes in everything")
  end
  local from, to = paw.time.local_beat(t.punch_start), paw.time.local_beat(t.punch_end)
  paw.notify(string.format("punch in at %s, out at %s", paw.time.format(from), paw.time.format(to)))
end
command(
  "punch",
  function(ctx: Context)
    local word = ctx.args[1]
    local from, to = bar_of(ctx.args[1]), bar_of(ctx.args[2])
    if from and to then
      set_punch(paw.time.bar_start(math.min(from, to)), paw.time.bar_start(math.max(from, to) + 1))
    elseif
      word == "selection"
      or (word == nil and not transport.punch_enabled and transport.punch_end <= transport.punch_start)
    then
      -- The first time, or when asked: the selection, else the loop.
      local a, b, what = punch_from_selection()
      if not a then
        return paw.notify("punch: select a stretch of time, or set the loop, or say `punch 5 8`", "warn")
      end
      set_punch(a, b)
      if keymap.mode == "x" then
        keymap.set_mode("n")
      end
      paw.notify(string.format("punch over %s: in at %s, out at %s", what, paw.time.format(a), paw.time.format(b)))
      return
    elseif word == "off" or word == "on" then
      transport.punch_enabled = word == "on" and transport.punch_end > transport.punch_start
    elseif word == nil then
      transport.punch_enabled = not transport.punch_enabled
    else
      return paw.notify("punch: `punch`, `punch 5 8` (bars), `punch selection`, `punch off`", "warn")
    end
    said_punch()
  end,
  {
    desc = "Record only between two points: toggle, `punch 5 8` (bars), `punch selection` (or the loop)",
    key = "gI",
    hint = "Punch in and out: record only between two points, or not",
  }
)
-- `tempo`, `tempo.ramp`, `tempo.remove`, `tempo.list`, `tempo.tap`, `timesig`.
paw.tempo.commands(command as TempoModule.Define)
-- `tempo.lane`, `tempo.move`.
paw.tempolane.commands(command as TempoModule.Define)
