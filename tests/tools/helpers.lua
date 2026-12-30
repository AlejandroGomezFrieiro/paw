--- The helpers that more than one test file uses. tests/suite.lua loads
--- this file with `dofile` and calls it with `T`: each helper is a field of
--- `T`. A helper has one home here, and the lint rule testhelpers
--- (tools/lint/testhelpers.lua) refuses a copy in a test file.
local api = paw.api

return function(T)
  --- The text on the message row now, "" when the row is empty.
  function T.message() return paw.ui.message and paw.ui.message.text or "" end

  --- The text of the last message that paw kept, "" when there is none.
  function T.last_message()
    local last = paw.ui.messages()[#paw.ui.messages()]
    return last and last.text or ""
  end

  --- True when a message that paw kept holds `text`.
  function T.said(text)
    for _, m in ipairs(paw.ui.messages()) do
      if m.text:find(text, 1, true) then return true end
    end
    return false
  end

  --- A mark in the list of messages: give it to `T.messages_since`.
  function T.message_mark() return paw.ui.messages()[#paw.ui.messages()] end

  --- The messages that came after `mark` (all of them when `mark` is nil).
  function T.messages_since(mark)
    local out, after = {}, mark == nil
    for _, m in ipairs(paw.ui.messages()) do
      if after then out[#out + 1] = m end
      if mark and m.serial == mark.serial then after = true end
    end
    return out
  end

  --- Read the errors of the message row with `:messages`, so that the next
  --- test does not see them, and close the list.
  function T.read_errors()
    paw.commands.exec("messages")
    paw.ui.close()
  end

  --- Fail with the whole text when `part` is not in `text`.
  function T.contains(text, part, what)
    if not text:find(part, 1, true) then error(string.format("%s: %q is not in\n%s", what or "text", part, text), 2) end
  end

  --- Fail with `what` when `cond` is false or nil.
  function T.ok(cond, what) T.eq(cond and true or false, true, what) end

  --- The number of `n` bytes at `at` of `s`, the low byte first.
  function T.little_endian(s, at, n)
    local v = 0
    for i = n, 1, -1 do
      v = v * 256 + s:byte(at + i - 1)
    end
    return v
  end

  --- The number of `n` bytes at `at` of `s`, the high byte first.
  function T.big_endian(s, at, n)
    local v = 0
    for i = 1, n do
      v = v * 256 + s:byte(at + i - 1)
    end
    return v
  end

  --- Whether a file or a folder is at `path`.
  function T.exists(path) return api.fs_stat(path) ~= nil end

  --- A folder `name` under T.scratch, made if it is not there.
  function T.scratch_dir(name)
    local dir = T.scratch .. "/" .. name
    os.execute("mkdir -p " .. T.sh_quote(dir))
    return dir
  end

  --- `s` in single quotes for the shell.
  function T.sh_quote(s) return "'" .. tostring(s):gsub("'", "'\\''") .. "'" end

  --- Nil when `program` is on the PATH. Else the reason to skip outside the
  --- dev shell: in the dev shell (`nix develop`) each program of the tests
  --- is there, so its absence is an error of the shell, not a skip.
  function T.need(program)
    local ok = os.execute("command -v " .. T.sh_quote(program) .. " >/dev/null 2>&1")
    if ok == true or ok == 0 then return nil end
    if os.getenv("IN_NIX_SHELL") then
      error("the dev shell has no " .. program .. ": the flake's devShell must bring it", 2)
    end
    return "needs " .. program
  end

  --- A Standard MIDI file of one note under the scratch folder: its path.
  function T.one_note_midi_file()
    local path = T.scratch .. "/one-note.mid"
    local data = "\0\144\60\64" .. "\96\128\60\0" .. "\0\255\47\0"
    T.write_file(path, "MThd\0\0\0\6\0\0\0\1\0\96" .. "MTrk\0\0\0" .. string.char(#data) .. data)
    return path
  end

  --- The path of python3, or nil and the reason to skip (see `T.need`).
  function T.python()
    local why = T.need("python3")
    if why then return nil, why end
    return io.popen("command -v python3"):read("*l")
  end

  --- The bytes of the samples of a WAV file (`info` from `T.render`, or a
  --- path): two renders with the same bytes null.
  function T.wav_data(info)
    local data = T.read_file(type(info) == "table" and info.path or info)
    return data:sub(data:find("data", 1, true) + 8)
  end

  --- The samples of a 32-bit float WAV file at `path` as a C array, and
  --- their count (all channels, in the order of the file).
  function T.float_samples(path)
    local ffi = require("ffi")
    local data = T.wav_data(path)
    local n = math.floor(#data / 4)
    local buf = ffi.new("float[?]", n)
    ffi.copy(buf, data, n * 4)
    return buf, n
  end

  --- Load the extension `name` of the checkout if it is not loaded, and give
  --- `require(name)`, then `require` of each other module name given.
  function T.extension(name, ...)
    if not paw.ext.loaded[name] then paw.ext.load("extensions/" .. name) end
    local out = { require(name) }
    for i, module in ipairs({ ... }) do
      out[i + 1] = require(module)
    end
    return unpack(out)
  end

  --- The kind of the first plugin of `format` whose name matches `pattern`.
  function T.plugin_kind(format, pattern)
    for _, info in ipairs(paw.device_types()) do
      if info.format == format and info.name:find(pattern) then return info.kind end
    end
  end

  --- The folder of the amp models that `PAW_TEST_NAM_MODELS` names, or nil
  --- if it names none. A folder without the models is an error.
  function T.nam_models()
    local dir = os.getenv("PAW_TEST_NAM_MODELS")
    if not dir or dir == "" then return nil end
    local file = io.open(dir .. "/BossLSTM-1x16.nam", "rb")
    if not file then
      error(
        "PAW_TEST_NAM_MODELS has no BossLSTM-1x16.nam: "
          .. dir
          .. ". Neural Amp Modeler moved its test models: change the path in flake.nix",
        0
      )
    end
    file:close()
    return dir
  end

  --- Run `fn` with the engine's test input on: a sine of 440 Hz at -12 dB,
  --- two channels. The engine starts again after `fn`, also after a failure.
  function T.with_test_input(fn)
    api.engine_restart({ test_input = { frequency = 440, level = -12, channels = 2 } })
    local ok, err = xpcall(fn, debug.traceback)
    api.engine_restart({})
    if not ok then error(err, 0) end
  end

  --- The largest id in a table of the project, at any depth.
  local function max_id(t)
    local most = 0
    for k, v in pairs(t) do
      if k == "id" and type(v) == "number" then
        most = math.max(most, v)
      elseif type(v) == "table" then
        most = math.max(most, max_id(v))
      end
    end
    return most
  end

  --- Give part `name` one more clip lane: a copy of its first lane of
  --- `kind`, named `lane_name`, with new ids and the arm `arm`. The project
  --- with the new lane is put in place, and the part is given.
  function T.add_clip_lane(name, kind, lane_name, arm)
    api.undo_checkpoint()
    local project = api.undo_project()
    for _, p in ipairs(project.parts) do
      if p.name == name then
        for _, lane in ipairs(p.lanes) do
          if lane.kind == kind then
            local copy = api.json_decode(api.json_encode(lane))
            local id = max_id(project) + 1
            copy.id, copy.name, copy.active = id, lane_name, id + 1
            copy.takes = { { id = id + 1, name = "1" } }
            copy.arm = arm
            p.lanes[#p.lanes + 1] = copy
            break
          end
        end
      end
    end
    api.project_replace(project)
    paw.flush()
    api.undo_checkpoint()
    return paw.part(name)
  end

  --- Move the clock until no clip of the project waits for its stretched file.
  function T.until_stretched()
    T.advance_until(function()
      for _, t in ipairs(paw.parts()) do
        for _, c in ipairs(api.clip_list(t.id)) do
          if c.stretching then return false end
        end
      end
      return true
    end, "the stretched clips to be made", 60000)
  end

  --- Run `fn` while the screen is `w` by `h`: the size that a split
  --- measures its room against.
  function T.sized(w, h, fn)
    local size = api.ui_size
    api.ui_size = function() return w, h end
    local ok, err = xpcall(fn, debug.traceback)
    api.ui_size = size
    if not ok then error(err, 0) end
  end

  --- The names of the windows on a screen of `w` by `h`, in order, bars
  --- left out.
  function T.windows(w, h)
    local out = {}
    for _, r in ipairs(paw.ui.arrange(w, h)) do
      if r.win then out[#out + 1] = r.name end
    end
    return table.concat(out, " ")
  end

  --- Where each window is on a screen of `w` by `h`, by view name.
  function T.window_rects(w, h)
    local out = {}
    for _, r in ipairs(paw.ui.arrange(w, h)) do
      out[r.name] = r
    end
    return out
  end

  --- The window of the mixer in the layout, or nil.
  function T.mixer_window()
    local function find(node)
      if node.view == "mixer" then return node end
      for _, child in ipairs(node) do
        local found = find(child)
        if found then return found end
      end
    end
    return find(paw.ui.layout)
  end

  --- The surface of the strip `key` that the last paint drew, or nil.
  function T.strip(key)
    for _, s in ipairs(paw.ui.rects.surfaces or {}) do
      if s.key == key then return s end
    end
  end

  --- One event of the terminal mouse: `kind` is "down", "up", "drag",
  --- "move" or "scroll"; the left button and no modifier if not given.
  function T.mouse(kind, x, y, button, mods)
    paw.ui.mouse({ kind = kind, x = x, y = y, button = button or "left", mods = mods or "" })
  end

  --- A press and a release at one cell.
  function T.click(x, y, button, mods)
    T.mouse("down", x, y, button, mods)
    T.mouse("up", x, y, button, mods)
  end

  --- A press at one cell, a drag of one cell toward the other, a drag to the
  --- other and a release there.
  function T.drag(x0, y0, x1, y1, button, mods)
    T.mouse("down", x0, y0, button, mods)
    local step_x = x1 > x0 and 1 or x1 < x0 and -1 or 0
    local step_y = y1 > y0 and 1 or y1 < y0 and -1 or 0
    T.mouse("drag", x0 + step_x, y0 + step_y, button, mods)
    T.mouse("drag", x1, y1, button, mods)
    T.mouse("up", x1, y1, button, mods)
  end

  --- Forget the last press, so that the next press is not a double click.
  function T.mouse_apart() paw.mouse.forget() end

  --- Feed the keys of `text` one at a time, with an undo step after each.
  function T.typed(text)
    for _, key in ipairs(paw.keymap.parse(text)) do
      paw.keymap.feed(key)
      api.undo_checkpoint()
    end
  end

  --- The label of the undo step that the project is at.
  function T.undo_label()
    local tree, at = api.undo_tree(), api.undo_current()
    for _, s in ipairs(tree.states) do
      if s.id == at then return s.label end
    end
  end

  --- The number of states of the undo tree.
  function T.undo_states() return #api.undo_tree().states end

  --- The text of the hint of `key` in the hints of the keys typed so far.
  function T.hint_of(key)
    for _, hint in ipairs(paw.keymap.hints() or {}) do
      if hint.key == key then return hint.desc end
    end
  end

  --- A note: `length` 1 if not given, `velocity` 80 if not given.
  function T.note(pitch, start, length, velocity)
    return { pitch = pitch, start = start, length = length or 1, velocity = velocity or 80 }
  end

  --- A part `name` with a device of each kind of `kinds`, in order.
  function T.part_with(name, kinds)
    local t = paw.add_part({ name = name })
    for _, kind in ipairs(kinds) do
      t:add_device(kind)
    end
    return t
  end

  --- The names of the parts of `ids`, with a space between them.
  function T.part_names(ids)
    local out = {}
    for i, id in ipairs(ids) do
      out[i] = api.part_get(id, "name")
    end
    return table.concat(out, " ")
  end

  --- The kinds of the devices of `part`, with a space between them.
  function T.device_kinds(part)
    local out = {}
    for i, d in ipairs(part:devices()) do
      out[i] = d.kind
    end
    return table.concat(out, " ")
  end

  --- The pitches of the notes of `clip`, with a space between them.
  function T.pitches(clip)
    local out = {}
    for i, n in ipairs(api.clip_notes(clip.id)) do
      out[i] = n.pitch
    end
    return table.concat(out, " ")
  end

  --- The notes of `clip` as "pitch@start+length", with a space between them.
  function T.notes_text(clip)
    local out = {}
    for _, n in ipairs(clip:notes()) do
      out[#out + 1] = string.format("%d@%g+%g", n.pitch, n.start, n.length)
    end
    return table.concat(out, " ")
  end

  --- The points of `lane` as "beat:value", with a space between them.
  function T.points_text(lane)
    local out = {}
    for i, p in ipairs(api.lane_points(lane)) do
      out[i] = string.format("%g:%g", p[1], p[2])
    end
    return table.concat(out, " ")
  end

  --- The changes of meter as "beat:num/den", with a space between them.
  function T.meter_text(changes)
    local out = {}
    for i, s in ipairs(changes or {}) do
      out[i] = string.format("%g:%d/%d", s.beat, s.num, s.den)
    end
    return table.concat(out, " ")
  end

  --- The lanes of the clip of `roll` as text: the focused lane has `>`.
  function T.lanes_text(roll)
    local state = roll:lanes(roll:clip())
    local out = {}
    for i, lane in ipairs(state.list) do
      out[i] = (state.focus == i and ">" or "") .. lane.kind .. (lane.number or "")
    end
    return table.concat(out, " ")
  end

  --- The lines of the text buffer in focus, as a list of strings.
  function T.buffer_lines()
    local out = {}
    for i, l in ipairs(paw.textbuf.buf().state.text.lines) do
      out[i] = l.text
    end
    return out
  end

  --- Type `:w` in the text buffer in focus, then `y`: give the steps of the
  --- plan that it showed, one on each line.
  function T.write_plan()
    T.keys(":w<CR>")
    T.eq(paw.ui.focused, "textbuf.plan", "the plan is shown")
    local shown = {}
    for _, step in ipairs(paw.ui.views:get("textbuf.plan").shown) do
      shown[#shown + 1] = step.text
    end
    T.keys("y")
    return table.concat(shown, "\n")
  end

  --- The gain of `db` decibels.
  function T.gain(db) return 10 ^ (db / 20) end

  --- A note of one beat for each pitch of `pitches`, one after the other
  --- from beat 0.
  function T.notes(pitches)
    local out = {}
    for i, p in ipairs(pitches) do
      out[i] = T.note(p, i - 1, 1)
    end
    return out
  end

  --- A drag through `input(kind, x, y, extra)`: a press, four moves on the
  --- line to the other point, and a release there.
  function T.drag_steps(input, x0, y0, x1, y1, extra)
    input("down", x0, y0, extra)
    for i = 1, 4 do
      input("move", x0 + (x1 - x0) * i / 4, y0 + (y1 - y0) * i / 4, extra)
    end
    input("up", x1, y1, extra)
  end

  --- The part Keys with the clip riff (C4, E4) at beat 0 and the clip hook
  --- (C5) at beat 8, both 8 beats long, and the cursor on the part. Gives
  --- the part and the two clips.
  function T.riff_and_hook()
    local t = paw.add_part({ name = "Keys" })
    local clip = t:add_clip({
      start = 0,
      length = 8,
      name = "riff",
      notes = { { pitch = 60, start = 0, length = 1 }, { pitch = 64, start = 1, length = 1 } },
    })
    local other =
      t:add_clip({ start = 8, length = 8, name = "hook", notes = { { pitch = 72, start = 0, length = 2 } } })
    paw.cursor.set_part(t)
    return t, clip, other
  end

  --- A test function that runs `cleanup` after each test, also after a
  --- failure: `local test = T.test_after(cleanup)`.
  function T.test_after(cleanup)
    return function(name, fn, opts)
      T.test(name, function()
        T.after(cleanup)
        return fn()
      end, opts)
    end
  end

  --- Stop the language servers, clear the diagnostics, and close the piano
  --- roll that they marked.
  function T.stop_lsp()
    paw.lsp.stop()
    paw.diagnostic.reset()
    while paw.ui.float do
      paw.ui.close()
    end
    paw.ui.views:get("pianoroll").clip_id = nil
    paw.ui.hide("pianoroll")
    paw.ui.focus("arrange")
  end

  --- Leave the piano roll with its one clip, hidden, in normal mode, and
  --- with no note value: `=` in insert mode sets one that stays.
  function T.close_roll()
    paw.keymap.feed("<Esc><Esc>")
    paw.ui.views:get("pianoroll"):set_step(nil)
    paw.roll_clips.only()
    paw.ui.hide("pianoroll")
    paw.ui.focus("arrange")
  end

  --- Make the main area of the graphical frontend `w` by `h` pixels until
  --- the test ends: its views are panes there. Then the views are on the
  --- terminal's screen again.
  function T.panes_area(w, h)
    paw.panes.area(w, h)
    T.after(function()
      paw.panes.area(0, 0)
      for name in pairs(paw.canvas.open_views) do
        paw.canvas.close(name)
      end
    end)
  end

  --- Whether paw has a kind of device `kind`.
  function T.has_device_kind(kind)
    for _, t in ipairs(api.device_types()) do
      if t.kind == kind then return true end
    end
    return false
  end

  --- Write a mono 16-bit WAV of a sine of `freq` Hz, `seconds` long, at
  --- `level` from 0 to 1 (0.5 if not given) and `rate` (48000 if not given).
  function T.sine_wav(path, seconds, freq, level, rate)
    rate = rate or 48000
    local samples = {}
    for i = 0, math.floor(seconds * rate) - 1 do
      samples[#samples + 1] = math.sin(2 * math.pi * freq * i / rate) * (level or 0.5)
    end
    return T.write_wav(path, samples, false, rate)
  end
end
