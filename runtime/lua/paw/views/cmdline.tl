--- @internal
-- The bottom row: a prompt while typing a command or answering a question,
-- otherwise the latest message.
local type contracts = require("paw.contracts")
local type types = require("paw.types")
local type GrabModule = require("paw.grab")
local type KeymapModule = require("paw.keymap")
local type UiModule = require("paw.ui")
local type CommandModule = require("paw.command")
local events = require("paw.events")
local api = paw.api

local type Buf = require("paw.buf")
local type Mode = KeymapModule.Mode
local type PromptMatch = types.PromptMatch

--- The payload of `command.pre`.
local record Ran
  command: string
end

--- Where the list of candidates is on the screen, in cells, and the first
--- candidate in it.
local record Popup
  x: number
  y: number
  w: number
  rows: number
  top: integer
end

--- A prompt that is open: what `open` was given, the mode to go back to,
--- the history, what the kernel opened, where the list is, and the grab
--- of the keys.
local record Prompt
  prompt: string
  on_submit: function(text: string)
  complete: function(text: string): {string | CommandModule.Entry}
  fill: function(text: string)
  preview: function(text: string): string, string
  still: boolean
  anchor: function(): types.Point
  on_key: function(key: string, text: string): boolean | string
  back: Mode
  held: boolean
  ghost: string
  label: string
  history: {string}
  history_name: string
  open: types.PromptOpen
  popup: Popup
  grab: GrabModule.Grab
  single: boolean
end

--- The prompt that is open, as a frontend draws it (`state`).
local record Shown
  prompt: string
  before: string
  after: string
  selected: boolean
  matches: {PromptMatch}
  first: integer
  total: integer
  match: integer
  note: string
  note_level: string
  anchored: boolean
  history: string
  ghost: string
end

local record M
  type Prompt = Prompt
  type Shown = Shown
  changed: function(find: boolean)
  open: function(opts: UiModule.InputOptions, on_submit: function(text: string))
  ask_key: function(prompt: string, on_key: function(key: string))
  ask: function(question: string | function(): string, choices: {UiModule.AskChoice}, on_answer: function(key: string))
  plan_key: function(key: string, plan: UiModule.PlanKeys)
  state: function(): Shown
  detach: function(): Prompt, string
  resume: function(state: Prompt, line: string)
  draw_popup: function(buf: Buf)
  draw_anchored: function(buf: Buf, a: Prompt, at: types.Point)
  read_value: function(text: string, now: number, parse?: function(text: string): (number, string)): number, string
  ask_value: function(opts: UiModule.AskOptions, set: function(value: number))
  unread_error: function(): types.Message
  read_errors: function()
  messages_hint: function(): string
  grabbing: function(): boolean
  grab: function(): GrabModule.Grab
  reader: function(): string
  describe_for_kernel: function()
end

local active: Prompt
-- A prompt open in one seat is that seat's; the history is everyone's.
-- The kernel keeps the text, the cursor, the completions and the note of
-- the prompt of each seat (crates/paw-core/src/cmdline.rs).
paw.seats.keep(
  "cmdline", function(): Prompt return active end, function(a: Prompt) active = a end, function(): Prompt return nil end
)

local function text(): string
  return api.cmdline_text() or ""
end

local function set_text(value: string)
  api.cmdline_set(value)
end

--- Tell the preview what the line is now (nil when the prompt closes),
--- and keep the few words it says back. While the Lua heap is full, only
--- the close is told: a preview can need more memory than the reserve.
local function preview(value: string)
  local a = active
  if not (a and a.preview) or value and paw.limit.full() then
    return
  end
  local ok, note, level = pcall(a.preview, value)
  if value and active == a then
    api.cmdline_note(ok and note or nil, ok and level or nil)
  end
end

local function finish(submit: boolean)
  local state, value = active, text()
  preview(nil)
  active = nil
  api.cmdline_close()
  if state.grab then
    state.grab:release()
  end
  paw.keymap.set_mode(state.back or "n")
  if submit and state.on_submit then
    if value ~= "" and state.history[#state.history] ~= value then
      table.insert(state.history, value)
    end
    if state.label and not state.held then
      api.undo_describe(state.label)
    end
    state.on_submit(value)
  end
end

--- Candidates as `{ text, label, desc }`: a completer may give plain
--- strings, each the whole text it would make.
local function candidates(): {PromptMatch}
  local ok, list = pcall(active.complete, text())
  local out: {PromptMatch} = {}
  local given: {string | CommandModule.Entry} = ok and list is {string | CommandModule.Entry} and list or {}
  for _, c in ipairs(given) do
    if c is CommandModule.Entry then
      local t = tostring(c.text or (c as {string})[1])
      out[#out + 1] = {text = t, label = c.label or t, desc = c.desc}
    else
      out[#out + 1] = {text = tostring(c), label = tostring(c)}
    end
  end
  return out
end

--- Work out what could finish the text as it is now; nothing is chosen
--- yet. The kernel finds the names of commands itself.
local function refresh()
  if not active.complete then
    return
  end
  local names = api.cmdline_complete()
  if names then
    api.cmdline_matches_set(names)
    return
  end
  if active.fill then
    active.fill(text())
    return
  end
  api.cmdline_matches_set(candidates())
end

--- Move through the candidates, putting the one chosen in the line.
local function complete(step: integer)
  if not active.complete then
    return
  end
  if not api.cmdline_choose(step) then
    refresh()
    api.cmdline_choose(step)
  end
end

--- Ask for the screen to be drawn after a key typed in the prompt. When the
--- line is all that changed (no anchor, no preview of another kind, no key of
--- its own), only the line and the list are drawn again over the frame
--- before: the other views cost a few ms, and they do not change.
local function redraw()
  local a = active
  if a and not a.anchor and not a.on_key and (a.still or not a.preview) then
    api.ui_redraw_line()
    return
  end
  api.ui_redraw()
end

--- After a key changed the prompt: the completions that Lua finds, the
--- preview when the kernel says that Lua hears the line, and the frame.
--- The list of completions follows what is typed, while the Lua heap is
--- not full: `<Tab>` still completes then.
local function settle(read: types.PromptRead)
  local heard = api.cmdline_settle(read)
  if heard.refresh and not paw.limit.full() then
    refresh()
  end
  if heard.lua then
    preview(text())
  end
  redraw()
end

--- A key that the kernel read changed the prompt, and Lua hears it
--- (`K.cmdline_changed`).
function M.changed(find: boolean)
  if not active then
    return
  end
  if find and not paw.limit.full() then
    refresh()
  end
  preview(text())
  redraw()
end

local COMPLETES: {string: integer} = {
  ["<Tab>"] = 1, ["<C-n>"] = 1, ["<Down>"] = 1, ["<S-Tab>"] = -1, ["<C-p>"] = -1, ["<Up>"] = -1
}

--- A key or a paste in the prompt. The kernel edits the text
--- (`paw.api.cmdline_edit`); a key of the prompt's own comes first.
local function on_key(key: string, pasted?: boolean)
  local a = active
  if pasted then
    api.cmdline_paste(key)
    return settle({kind = "edited", refresh = false})
  end
  -- Text a prompt came with is selected: the first key typed replaces it, a
  -- key that deletes clears it, and a motion key takes the selection off.
  local unselected = api.cmdline_unselect(key)
  if unselected then
    return settle(unselected)
  end
  -- The prompt's own keys first: a lyric's Space puts the syllable down
  -- and goes on to the next note with the prompt still open.
  if a.on_key then
    local ok, took = pcall(a.on_key, key, text())
    if ok and took ~= nil and active == a then
      if took is string then
        set_text(took)
        api.cmdline_matches_set(nil)
      end
      preview(text())
      return redraw()
    end
  end
  if key == "<C-f>" and a.history_name then
    -- The history of the prompt, in a window to edit as text (paw/cmdwin.tl).
    require("paw.cmdwin").edit()
    return
  end
  local read = api.cmdline_edit(key)
  if read and read.kind == "enter" then
    return finish(true)
  end
  if read and read.kind == "closes" then
    return finish(false)
  end
  if read then
    return settle(read)
  end
  if key == "<CR>" then
    -- A directory chosen from the list is gone into rather than run.
    refresh()
    return redraw()
  elseif key == "<Esc>" or key == "<C-c>" then
    return finish(false)
  elseif COMPLETES[key] then
    complete(COMPLETES[key])
    return settle({kind = "chose"})
  end
  redraw()
end

--- Start a prompt. `opts`: `prompt`, `text` (initial), `complete(text)` which
--- returns what the text could become, and `history` (a name; prompts with
--- the same name share their history), `label` (what the undo step the
--- answer makes is called; by default the prompt), `preview(text)` (called
--- as the text changes, and with nil when the prompt closes; it may return
--- a few words to show at the right end, and "error" as a second value when
--- they say what is wrong; `on_change` is another name for it), `anchor()`
--- (where to draw the prompt: `{ x, y }` in cells of the screen, beside
--- what it is about, or nil for the bottom row), `on_key(key, text)` (a
--- key the prompt handles itself before the line does: it returns true
--- when it took the key, or the new text of the line), `mode` (the mode to
--- go back to when it closes: "i" when it opened from insert mode or from
--- a prompt that holds an insert, which it keeps, else "n"), `ghost` (examples shown
--- dimly in the empty line), `still` (a preview that asks for a whole
--- frame itself when it changes another view; the other keys then draw only
--- the line and the list). `text` comes selected, so
--- that typing replaces it (`select = false` keeps it to be added to; so
--- does the `:` line). Candidates are strings, or
--- `{ text = whole line, label = the part shown, desc = ... }`. They are
--- listed above the prompt as it is typed; Tab and Shift-Tab (or Ctrl-n,
--- Ctrl-p) choose one into the line, Enter runs the line. `ex` marks the
--- command line: the kernel completes the names of commands, and the
--- preview hears only the lines that can act on something
--- (crates/paw-core/src/cmdline.rs).
function M.open(opts: UiModule.InputOptions, on_submit: function(text: string))
  opts = opts or {}
  local name = opts.history or opts.prompt or ""
  local held = paw.keymap.inserting()
  if active and active.grab then
    active.grab:release()
  end
  active = {
    prompt = opts.prompt or "",
    on_submit = on_submit,
    complete = opts.complete,
    fill = opts.fill,
    preview = opts.preview or opts.on_change,
    still = opts.still,
    anchor = opts.anchor,
    on_key = opts.on_key,
    back = (opts.mode or (held and "i" or "n")) as Mode,
    held = held,
    ghost = opts.ghost,
    label = opts.label or (opts.prompt or ""):match("^(%a[^:]*%a)"),
    history = paw.cmdline.history.lines(name),
    history_name = name,
  }
  local history: {string} = {}
  for i = 1, #active.history do
    history[i] = active.history[i]
  end
  local start = opts.text or ""
  local preview_kind: types.PromptPreview = not active.preview and "none" or opts.ex and "ex" or "each"
  local completion: types.PromptCompletion = not opts.complete and "none" or opts.ex and "ex" or "lua"
  local draws: types.PromptDraws = not opts.anchor and (opts.still or not active.preview) and "line" or "whole"
  active.open = {
    prompt = active.prompt,
    text = start,
    selected = start ~= "" and opts.select ~= false and opts.prompt ~= ":",
    history = history,
    reads = opts.on_key == nil,
    complete = completion,
    preview = preview_kind,
    draws = draws,
  }
  api.cmdline_open(active.open)
  if start ~= "" then
    preview(start)
  end
  active.grab = paw.ui.grab(on_key, function() finish(false) end)
  active.grab.takes_alt = function(key: string): boolean return key == "<A-BS>" end
  paw.keymap.set_mode("c")
end

--- Ask a question answered with one key, as Vim's `:s///c` does: the
--- prompt shows until a key is typed, and `on_key(key)` gets it (`<Esc>`
--- too). It may ask again. Asked from insert mode, it keeps the insert.
function M.ask_key(prompt: string, take: function(key: string))
  if active and active.grab then
    active.grab:release()
  end
  local asked: Prompt = {prompt = prompt, history = {}, single = true}
  active = asked
  api.cmdline_open({prompt = prompt})
  local back: Mode = paw.keymap.inserting() and "i" or "n"
  local function close()
    asked.grab:release()
    if active == asked then
      active = nil
      api.cmdline_close()
      paw.keymap.set_mode(back)
    end
  end
  asked.grab = paw.ui.grab(function(key: string) close(); take(key) end, close)
  paw.keymap.set_mode("c")
end

--- Ask a question that one key answers. The command row shows `question`
--- and each choice: `Str Pad is frozen: unfreeze it? y unfreezes, n keeps
--- it`. `on_answer` gets the key of the choice, typed in either case.
--- `Esc` cancels, and any other key closes the question with a message:
--- `on_answer` gets nil, and then the key does what it does, so that a
--- command typed while the question showed runs, and `.` can repeat it.
--- A question that an event handler or a timer asks shows after the typed
--- keys and when no prompt is open. A key typed before it showed is no
--- answer: a key of a choice is dropped, and another key does what it
--- does, and then the question shows again. `question` can be a function
--- that gives the question each time it shows, or nil when it has no
--- reason any more.
---   paw.ui.ask("Replace it?", { { key = "y", does = "replaces it" }, { key = "n", does = "keeps it" } }, function(key) ... end)
function M.ask(question: string | function(): string, choices: {UiModule.AskChoice}, on_answer: function(key: string))
  local words: {string} = {}
  for i, choice in ipairs(choices) do
    words[i] = choice.key .. " " .. choice.does
  end
  local choices_text = table.concat(words, ", ")
  local asked: string
  local opened: integer
  local answer, show: function(key: string), function()
  local function answer_unseen(key: string)
    for _, choice in ipairs(choices) do
      if key == "<CR>" or choice.key:lower() == key:lower() then
        paw.ui.say_unseen(key)
        return M.ask_key(asked .. " " .. choices_text, answer)
      end
    end
    paw.ui.ask_later(show)
    paw.keymap.normal(key)
  end
  answer = function(key: string)
    if opened and api.typed_unseen(opened) then
      return answer_unseen(key)
    end
    for _, choice in ipairs(choices) do
      if choice.key:lower() == key:lower() then
        return on_answer(choice.key)
      end
    end
    if key == "<Esc>" or key == "<C-c>" then
      return on_answer(nil)
    end
    paw.notify("the question is closed: " .. asked)
    on_answer(nil)
    paw.keymap.normal(key)
  end
  show = function()
    if question is string then
      asked = question
    else
      asked = question()
    end
    if not asked then
      return
    end
    opened = not api.asked_by_input() and api.frames_shown() or nil
    M.ask_key(asked .. " " .. choices_text, answer)
  end
  paw.ui.after_typed_ahead(show)
end
--- Ask a question that one key answers: `paw.ui.ask(text, choices, on_answer)`
--- as `paw.cmdline.ask` asks it.
paw.ui.ask = M.ask

--- The key of a float that shows a plan: `y` or `<CR>` does the plan, and
--- `j` `k` scroll it. Each other key closes the plan with no change and
--- says so, and does nothing more, because a key that also acted on the
--- song would change what the message says did not change. `:` alone
--- opens the command line too, so the `<CR>` of a typed command never
--- does the plan. A `y` or a `<CR>` that was typed before the plan showed
--- does nothing.
function M.plan_key(key: string, plan: UiModule.PlanKeys)
  if key == "y" or key == "Y" or key == "<CR>" then
    if paw.ui.float_unseen() then
      paw.ui.say_unseen(key)
    else
      plan.apply()
    end
  elseif key == "j" or key == "<Down>" then
    plan.scroll(1)
  elseif key == "k" or key == "<Up>" then
    plan.scroll(-1)
  else
    plan.back()
    paw.notify("the plan is closed, and nothing changed" .. (plan.what and ": " .. plan.what or ""))
    if key == ":" then
      paw.keymap.normal(key)
    end
  end
end
--- Give a key to a float that shows a plan, so that the float answers it
--- as every question of paw does: `paw.ui.plan_key(key, plan)`.
paw.ui.plan_key = M.plan_key

--- Where an anchored prompt is drawn now, `{ x, y }` in cells, or nil.
local function anchored(a: Prompt): types.Point
  if not (a and a.anchor) then
    return nil
  end
  local ok, at = pcall(a.anchor)
  if ok and at is types.Point and at.x and at.y then
    return at
  end
end

--- The prompt that is open, for a frontend that draws its own: what it asks,
--- the text so far, and how many characters of it are before the cursor;
--- `anchored` when it is drawn beside what it is about.
function M.state(): Shown
  local s = active and api.cmdline_state()
  if not s then
    return nil
  end
  return {
    prompt = active.prompt,
    before = s.before,
    after = s.after,
    selected = s.selected or nil,
    matches = s.matches,
    first = s.first,
    total = s.total,
    match = s.chosen,
    note = s.note,
    note_level = s.level,
    anchored = active.anchor ~= nil,
    history = active.history_name,
    ghost = active.ghost,
  }
end

--- Close the open prompt without running it, and give it back, with the
--- text typed so far, so that `resume` can run it later. Nil when no prompt
--- with a history is open.
function M.detach(): Prompt, string
  local a = active
  if not (a and a.history_name) then
    return nil
  end
  local typed = text()
  finish(false)
  return a, typed
end

--- Run a prompt that `detach` gave, with `line` as its text, as if it was
--- typed there and Enter was pressed: the line goes in its history.
function M.resume(state: Prompt, line: string)
  active = state
  api.cmdline_open(state.open)
  set_text(line)
  finish(true)
end

local MAX_ROWS = 10

--- A description in the list: its first line, without the examples.
local draw_list: function(buf: Buf)
local function brief(desc: string): string
  return (desc:match("^[^\n]*"):gsub(":? `.*$", ""))
end

--- The candidate at the place `i` of the whole list, which the state holds
--- only around the one chosen.
local function candidate(v: Shown, i: number): PromptMatch
  return v.matches[math.floor(i - v.first + 1)]
end

--- The list of candidates, over the bottom of the screen immediately above
--- the command line. It starts below the word that they complete.
function M.draw_popup(buf: Buf)
  local a = active
  local at = anchored(a)
  if at then
    M.draw_anchored(buf, a, at)
    return
  end
  if not a or a.single then
    return
  end
  -- The list is a live part over the rows above the line, so that a key in
  -- the prompt draws only it (`redraw`); it is drawn on the whole screen's
  -- buffer, which it keeps.
  local top = math.max(0, buf.height - 1 - MAX_ROWS)
  paw.ui.live(buf:sub(0, top, buf.width, buf.height - 1 - top), draw_list)
end

--- The candidates of the line, in `buf`: the rows just above the line.
draw_list = function(buf: Buf)
  local a = active
  local v = M.state()
  if not (v and v.total > 0) then
    return
  end
  local n = v.total
  local rows = math.min(MAX_ROWS, n, buf.y + buf.height - 1)
  if rows < 1 then
    return
  end
  local top = 1
  if v.match > rows then
    top = math.floor(v.match - rows + 1)
  end
  local label_w, desc_w = 0, 0
  for i = top, top + rows - 1 do
    local c = candidate(v, i)
    label_w = math.max(label_w, api.str_width(c.label))
    if c.desc and c.desc ~= "" then
      desc_w = math.max(desc_w, api.str_width(brief(c.desc)))
    end
  end
  label_w = math.min(label_w, math.max(8, math.floor(buf.width / 2) - 4))
  desc_w = math.min(desc_w, 56)
  local width = 2 + label_w + (desc_w > 0 and 2 + desc_w or 0) + 2
  width = math.min(width, buf.width)
  desc_w = math.max(0, width - 2 - label_w - 2 - 2)
  -- Under the start of the word being completed.
  local current = candidate(v, math.max(1, v.match))
  local offset = api.str_width(current.text) - api.str_width(current.label)
  if v.match == 0 then
    -- Nothing chosen yet: the typed text is a prefix of what it completes.
    offset = math.min(offset, api.str_width(text()))
  end
  local x = api.str_width(a.prompt) + math.max(0, offset) - 2
  x = math.max(0, math.min(x, buf.width - width))
  local y = buf.height - rows
  a.popup = {x = x, y = buf.y + y, w = width, rows = rows, top = top}
  for row = 0, rows - 1 do
    local i = top + row
    local c = candidate(v, i)
    local sel = i == v.match
    buf:fill(x, y + row, width, 1, " ", sel and "PmenuSel" or "Pmenu")
    if sel then
      buf:text(x, y + row, "▶", "PmenuSel")
    end
    buf:text(x + 2, y + row, paw.util.fit(c.label, label_w), sel and "PmenuSel" or "Pmenu")
    if desc_w > 0 and c.desc then
      buf:text(x + 2 + label_w + 2, y + row, paw.util.fit(brief(c.desc), desc_w), sel and "PmenuSelDesc" or "PmenuDesc")
    end
  end
  -- More than fit: a thumb on the right edge says where in the list this is.
  if n > rows then
    local size = math.max(1, math.floor(rows * rows / n))
    local at = math.floor((top - 1) / (n - rows) * (rows - size) + 0.5)
    for row = 0, rows - 1 do
      buf:text(x + width - 1, y + row, (row >= at and row < at + size) and "┃" or "│", "PmenuThumb")
    end
  end
end
--- The command line's list as a box over a screen of `width` by `height`
--- cells, for the kernel to compose: none while no list shows.
paw.ui.popup_overlays = function(width: integer, height: integer): {UiModule.Overlay}
  local a = active
  if not a or (a.single and not anchored(a)) then
    return {}
  end
  return {
    {key = "popup", x = 0, y = 0, w = width, h = height, paint = M.draw_popup},
  }
end

--- A prompt drawn beside what it is about (`anchor`): one line in a small
--- float with the few words its preview says, and the candidates under it
--- (over it when there is no room below).
function M.draw_anchored(buf: Buf, a: Prompt, at: types.Point)
  local v = M.state()
  local typed = v.before .. v.after
  local note = v.note or ""
  local ghost = typed == "" and a.ghost or nil
  local width = api.str_width(a.prompt) + math.max(
    api.str_width(typed) + 1, ghost and api.str_width(ghost) + 1 or 12
  ) + 2
  if note ~= "" then
    width = width + api.str_width(note) + 2
  end
  width = math.min(math.max(width, 24), buf.width)
  local x = math.max(0, math.min(at.x, buf.width - width))
  local y = math.max(0, math.min(at.y, buf.height - 2))
  buf:fill(x, y, width, 1, " ", "Pmenu")
  local used = buf:text(x + 1, y, a.prompt, "PmenuSel")
  local room = width - used - 2
  buf:text(x + 1 + used, y, paw.util.fit(typed, math.max(1, room)), "Pmenu")
  -- Examples of what to type, dim, until something is typed over them.
  if ghost then
    buf:text(x + 1 + used, y, paw.util.fit(ghost, math.max(1, room)), "PmenuDesc")
  end
  if note ~= "" then
    local w = math.min(api.str_width(note), math.max(0, room - api.str_width(typed) - 2))
    if w >= 4 then
      buf:text(x + width - 1 - w, y, paw.util.fit(note, w), v.note_level == "error" and "Warn" or "PmenuDesc")
    end
  end
  local before = v.before
  api.ui_cursor(x + 1 + used + api.str_width(before), y)
  a.popup = nil
  local n = v.total
  if n == 0 then
    return
  end
  local below = buf.height - y - 2
  local rows = math.min(MAX_ROWS, n, math.max(below, y))
  if rows < 1 then
    return
  end
  local top = 1
  if v.match > rows then
    top = math.floor(v.match - rows + 1)
  end
  local label_w, desc_w = 0, 0
  for i = top, top + rows - 1 do
    local c = candidate(v, i)
    label_w = math.max(label_w, api.str_width(c.label))
    if c.desc and c.desc ~= "" then
      desc_w = math.max(desc_w, api.str_width(brief(c.desc)))
    end
  end
  local list_w = math.min(buf.width, 2 + label_w + (desc_w > 0 and 2 + math.min(desc_w, 40) or 0) + 1)
  desc_w = math.max(0, list_w - 2 - label_w - 3)
  local lx = math.max(0, math.min(x, buf.width - list_w))
  local ly = below >= rows and y + 1 or y - rows
  a.popup = {x = lx, y = ly, w = list_w, rows = rows, top = top}
  for row = 0, rows - 1 do
    local i = top + row
    local c = candidate(v, i)
    local sel = i == v.match
    buf:fill(lx, ly + row, list_w, 1, " ", sel and "PmenuSel" or "Pmenu")
    buf:text(lx + 1, ly + row, paw.util.fit(c.label, label_w), sel and "PmenuSel" or "Pmenu")
    if desc_w > 0 and c.desc then
      buf:text(
        lx + 2 + label_w + 1, ly + row, paw.util.fit(brief(c.desc), desc_w), sel and "PmenuSelDesc" or "PmenuDesc"
      )
    end
  end
end

-- The pointer on the list: a click puts a candidate in the line, a second
-- click on it (or a double click) runs the line; the wheel moves through
-- the list.
paw.mouse.overlays[#paw.mouse.overlays + 1] = function(e: contracts.MouseEvent): boolean
  local a = active
  local v = M.state()
  local p = v and v.total > 0 and a.popup
  if not p or e.x < p.x or e.x >= p.x + p.w or e.y < p.y or e.y >= p.y + p.rows then
    return false
  end
  if e.kind == "down" then
    local i = p.top + e.y - p.y
    if i >= 1 and i <= v.total then
      local again = i == v.match
      complete(math.floor(i - v.match))
      if again or e.double then
        on_key("<CR>")
      end
    end
  else
    local step = paw.mouse.wheel(e)
    if step then
      complete(step)
    end
  end
  return true
end

--- Read a typed value against the one there is now. A number is the value
--- itself, with its sign: `-6` is -6, `+3` is 3 (`=-6` is -6 too). `+=2`
--- and `-=3` change `now` by a step. `parse(text)` reads one absolute
--- value, or gives nil and the reason (default: a number, with any unit
--- after it ignored). Nil and the reason of `parse`, if it gives one, when
--- the text says nothing usable.
function M.read_value(typed: string, now: number, parse?: function(text: string): (number, string)): number, string
  parse = parse or function(t: string): number, string return tonumber((t:match("^%s*([%+%-]?[%d%.]+)"))) end
  local line = typed:match("^%s*(.-)%s*$")
  if line == "" then
    return nil
  end
  local sign, rest = line:match("^([%+%-])=%s*(.+)$")
  if sign then
    local by, why = parse(rest)
    if not by then
      return nil, why
    end
    return now + (sign == "-" and -by or by)
  end
  return parse((line:gsub("^=%s*", "")))
end

--- Ask for an exact value on the command line: a number is the value, with
--- its sign (`-6` is -6 dB), and `+=2` and `-=3` change the current value
--- by a step.
---   paw.ui.ask_value({ label = "Volume", now = -8, unit = "dB", min = -60, max = 12 }, function(v) ... end)
--- With `unit`, the prompt says that a number with no unit is in it.
--- The options are `show(value)`, which writes the current value,
--- `parse(text)`, which reads one absolute value or gives nil and the
--- reason, and `min` and `max`, the limits of the value. A value past a
--- limit is set to the limit, and a message says so. A text after the
--- value that `parse` gives is a note on how it read the value: the
--- message gives it after the value that is set.
function M.ask_value(opts: UiModule.AskOptions, set: function(value: number))
  local now = opts.now
  local function show(value: number): string
    return opts.show and opts.show(value)
      or (string.format("%g", value) .. (opts.unit and opts.unit ~= "" and " " .. opts.unit or ""))
  end
  M.open(
    {
      prompt = string.format(
        "%s %s → (%s, +=2 -=3 step): ",
        opts.label,
        show(now),
        opts.unit and opts.unit ~= "" and ("a number is in " .. opts.unit) or "-6 sets"
      ),
      history = "value",
      label = "Set " .. opts.label,
    },
    function(answer: string)
      local typed, why = M.read_value(answer, now, opts.parse)
      if not typed then
        return paw.notify(why or ("not a value: `" .. answer .. "`"), "warn")
      end
      local value = math.min(opts.max or typed, math.max(opts.min or typed, typed))
      set(value)
      if why and value == typed then
        paw.notify(string.format("%s set to %s (%s)", opts.label, show(value), why))
      elseif value ~= typed then
        paw.notify(
          string.format(
            "%s set to %s, the %s: %s is past it",
            opts.label,
            show(value),
            value == opts.max and "most" or "least",
            show(typed)
          ),
          "warn"
        )
      end
    end
  )
end
paw.ui.ask_value = M.ask_value

--- The last error, if it has not been read in the messages since, for
--- a minute at most.
function M.unread_error(): types.Message
  return api.message_unread_error()
end

--- Count every error shown so far as read: the key line stops naming it.
function M.read_errors()
  api.messages_read()
end

--- How to see every message: the key for the messages, and the command.
function M.messages_hint(): string
  local map = paw.keymap.first(
    "n", function(m: KeymapModule.Map): boolean return m.rhs == "pick.messages" or m.rhs == "messages" end
  )
  if map then
    return paw.keymap.human(map.lhs) .. " or :messages"
  end
  return ":messages"
end

-- A look at the messages reads the errors shown so far. A mark on each
-- message, not a time: an error that comes in the same millisecond as the
-- look is still news.
paw.on(
  events.event("command.pre") as events.Event<Ran>,
  function(e: Ran)
    if e.command == "messages" or e.command == "pick.messages" then
      M.read_errors()
    end
  end
)

--- The prompt on its line.
local function draw_line(buf: Buf, ctx: contracts.RenderContext)
  local v = M.state()
  local used = buf:text(0, 0, active.prompt, "Accent")
  local typed = buf:text(used, 0, v.before .. v.after, v.selected and "Visual" or "Normal")
  if typed == 0 and active.ghost then
    buf:text(used, 0, paw.util.fit(active.ghost, math.max(1, buf.width - used - 1)), "Dim")
  end
  -- What the line would do, at the right end while there is room.
  local note = v.note
  if note and note ~= "" then
    local w = api.str_width(note)
    local room = buf.width - used - typed - 3
    if room >= 8 then
      buf:text(
        buf.width - math.min(w, room) - 1,
        0,
        w > room and paw.util.fit(note, room) or note,
        v.note_level == "error" and "Warn" or "Dim"
      )
    end
  end
  local before = v.before
  api.ui_cursor(ctx.x + used + api.str_width(before), ctx.y)
end

--- Describe the line when no prompt is on it, which the kernel draws:
--- the keys that wait, the message of now, or the keys worth knowing here.
--- With `prompt`, the kernel draws it in their place.
local function describe_rest(prompt?: string)
  local topic = paw.help and paw.help.topic_of(paw.ui.focused)
  local g = paw.draw.g
  api.keys_held(paw.keymap.held())
  api.cmdrow_set(
    {
      prompt = prompt,
      insert = paw.keymap.mode == "i",
      keybar = paw.opt.keybar and true or false,
      keys = paw.ui.keybar.entries(),
      help = topic or nil,
      messages = M.messages_hint(),
      dot = g.dot,
      ellipsis = g.ellipsis,
    }
  )
end

--- Whether the keys go to a prompt of the command line, and not to
--- another grab (a menu, `:step.learn`).
function M.grabbing(): boolean
  return active ~= nil and active.grab ~= nil and paw.ui.grabbed() == active.grab
end

--- The grab of the prompt that is open, or nil.
function M.grab(): GrabModule.Grab
  return active and active.grab
end

--- The reader of the keys while a prompt of the command line has them
--- and the kernel can read them (crates/paw-core/src/cmdline.rs), or nil.
function M.reader(): string
  return M.grabbing() and active and active.open and active.open.reads and "cmdline" or nil
end

--- While the Lua heap is full, Lua draws no frame (paw/limit.tl): the
--- kernel draws the command row, with the prompt and what is typed in it.
function M.describe_for_kernel()
  describe_rest(active and not anchored(active) and active.prompt .. text() or nil)
end

--- The command row as a view: the kernel draws it, from what `bar`
--- describes, while no prompt is on it.
local record Row is contracts.View
end

local row: Row = {
  focusable = false,
  -- Nothing in it moves on its own as the song plays (paw/ui.tl).
  still = true,
  -- Without a prompt, the kernel draws the line with the message of now:
  -- a message of the kernel shows with no call into Lua.
  bar = function(_: contracts.View): types.Bar
    if active and not anchored(active) then
      return nil
    end
    describe_rest()
    return "command"
  end,
  --- What the line is described from between whole frames: the keys that
  --- wait and the line of keys. The message of now is the kernel's.
  live_stamp = function(_: contracts.View): string
    return table.concat({paw.keymap.held(), paw.ui.keybar.stamp(), tostring(paw.opt.keybar)}, "\0")
  end,
  render = function(_: contracts.View, given: contracts.Buf, ctx: contracts.RenderContext)
    local buf = given as Buf
    if active and not anchored(active) then
      -- A live part: a key in the prompt draws only it and the list.
      paw.ui.live(
        buf,
        function(line: Buf)
          if active then
            draw_line(line, ctx)
          end
        end
      )
      return
    end
    -- Drawn by itself, for a window: the message of now.
    local message = paw.ui.message
    if message then
      buf:text(0, 0, message.text:match("^[^\n]*"), message.level == "error" and "Error" or "Info")
    end
  end,
}
paw.ui.view("cmdline", row)

require("paw.turn").on(
  "key reader", function() api.keys_reader_set(paw.keymap.reader(M.reader())); api.keys_to_cmdline(M.grabbing()) end
)

return M
