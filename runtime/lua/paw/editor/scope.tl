local command = require("paw.command")
local editor = require("paw.editor")
local timegrid = require("paw.timegrid")
local type contracts = require("paw.contracts")
local type objects = require("paw.objects")
local type LayoutModule = require("paw.layout")

local type NoteEditor = contracts.NoteEditor
local type Editor = contracts.Editor

--- `paw.editor.scope`: an editor of a clip as the innermost scope of the
--- arrange view. `Enter` opens the editor in the window at the place of
--- the arrange cursor (`paw.editor.start_tick`). `zw` goes up to the view
--- that it opened from, and the arrange cursor takes the time of the
--- editor. An editor in a window of its own stays there, and the arrange
--- view gets the keys. `zW` goes up to the whole song. `]z` `[z` show the
--- next and the previous clip of the part in the same editor.
local record M
end

--- A view that edits one clip and is no editor of `paw.editor`, as the
--- drum grid and notation are: its clip, the song beat of its cursor,
--- and how it shows another clip.
local record ClipView
  clip_id: integer
  clip: function(self: ClipView): objects.Clip
  play_beat: function(self: ClipView): number
  edit: function(self: ClipView, clip: objects.Clip)
end

--- The view of the clip in the window with the keys: the clip, the tick
--- of the cursor, and the view when it is no note editor. Nil when the
--- window shows no clip.
local function focused_clip(): objects.Clip, integer, ClipView
  local v = editor.focused()
  if v then
    return v:clip(), v.tick, nil
  end
  local name = paw.ui.focused
  local other = (paw.ui.instance(name) or paw.ui.views:get(name)) as ClipView
  if not (other and other.clip and other.edit) then
    return nil, nil, nil
  end
  local clip = other:clip()
  local beat = other.play_beat and other:play_beat() or clip and clip.start
  return clip, beat and timegrid.tick(beat), other
end

--- What the window `win` of an editor showed before the editor opened in
--- it in its place (`Enter`, `paw.ui.edit`), or nil.
local function origin_of(win: LayoutModule.Node): LayoutModule.Alt
  return win and win.origin
end

--- Go up from the editor in the current window: the window shows again
--- the view that the editor opened from. An editor that has a window of its
--- own (beside the arrange view, or from a saved screen) opened from no
--- view: its window stays, and the arrange view gets the keys. The arrange
--- cursor goes to the part of the clip, at the tick of the editor. With
--- `song`, the arrange view also shows the whole song.
function M.leave(song: boolean)
  local win = paw.layout.current()
  local clip, tick = focused_clip()
  if not clip then
    return
  end
  local origin = origin_of(win)
  if origin then
    win.origin = nil
    local back = paw.layout.show_in(
      win, origin.view, origin.buf and paw.layout.buffers[origin.buf] and origin.buf or nil
    )
    if back and back.alt then
      back.alt.editor = true
    end
  else
    paw.ui.focus("arrange")
    paw.notify("the arrange view has the keys: `<C-w>p` goes back to " .. paw.layout.called(win.view))
  end
  if paw.ui.focused == "arrange" then
    paw.cursor.set_part(clip:part().id)
    paw.cursor.set_tick(tick)
  end
  if song then
    paw.commands.run("widen!")
  end
end

--- True when the editor `e` edits clips of `kind`. With no editor, the
--- view edits the kind of its own clip only.
local function edits(e: Editor, kind: string, own: string): boolean
  if not e then
    return kind == own
  end
  for _, other in ipairs(editor.list(kind)) do
    if other.name == e.name then
      return true
    end
  end
  return false
end

--- The clips of the part of `clip` that the editor `e` edits, by start.
local function row_of(clip: objects.Clip, e: Editor): {objects.Clip}
  local out: {objects.Clip} = {}
  for _, c in ipairs(clip:part():clips()) do
    if edits(e, c.kind as string, clip.kind as string) then
      out[#out + 1] = c
    end
  end
  table.sort(
    out,
    function(a: objects.Clip, b: objects.Clip): boolean
      if a.start ~= b.start then
        return a.start < b.start
      end
      return a.id < b.id
    end
  )
  return out
end

--- Show the clip `count` clips after the one of the focused editor
--- (`dir` 1), or before it (-1), on the same part, in the same editor
--- and window, with the cursor at its start.
function M.step_clip(dir: integer, count?: integer)
  local clip, _, other = focused_clip()
  local e = not other and editor.of_view(paw.ui.focused) or nil
  if not (clip and (e or other)) then
    return paw.notify("no clip in this window", "warn")
  end
  local row = row_of(clip, e)
  local at = 1
  for i, c in ipairs(row) do
    if c.id == clip.id then
      at = i
    end
  end
  local to = math.max(1, math.min(#row, at + dir * (count or 1)))
  if to == at then
    return paw.notify(
      string.format("no clip %s %s on %s", dir > 0 and "after" or "before", clip.name, clip:part().name)
    )
  end
  local next_clip = row[to]
  if other then
    other:edit(next_clip)
  else
    local ok, why = editor.open(next_clip, e.name)
    if not ok then
      return paw.notify(why, "warn")
    end
    local shown = editor.focused() as NoteEditor
    if shown then
      shown:take_cursor(timegrid.tick(next_clip.start), shown.pitch)
    end
  end
  paw.notify(string.format("%s · clip %d of %d on %s", next_clip.name, to, #row, clip:part().name))
end

command.define(
  "editor.up",
  function(): command.Result M.leave(false) end,
  {desc = "Leave the editor of a clip: the keys go to the view that it opened from, at the time of the editor"}
)
command.define(
  "editor.song",
  function(): command.Result M.leave(true) end,
  {desc = "Leave the editor of a clip and show the whole song"}
)
command.define(
  "editor.next_clip",
  function(ctx: command.Context): command.Result M.step_clip(1, ctx.count) end,
  {desc = "Show the next clip of the part in this editor"}
)
command.define(
  "editor.prev_clip",
  function(ctx: command.Context): command.Result M.step_clip(-1, ctx.count) end,
  {desc = "Show the clip before this one on the part, in this editor"}
)

return M
