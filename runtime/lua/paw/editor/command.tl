local command = require("paw.command")
local editor = require("paw.editor")
local type contracts = require("paw.contracts")
local type objects = require("paw.objects")

local type Editor = contracts.Editor

--- `:editor [name]` and its picker: open the clip of the focused editor,
--- else the clip under the cursor, in another editor of its kind. From a
--- window of an editor (`<Space>ve`), the other editor takes the window.
local record M
end

--- The clip that `:editor` opens: the clip of the focused editor, else
--- the clip under the cursor of the arrange view.
local function subject_clip(): objects.Clip
  local note = editor.focused()
  local clip = note and note:clip()
  return clip or paw.cursor.clip()
end

--- Open `clip` in `e`, and say so, or say why not. From a window of an
--- editor, `e` takes its place in the window, with the same cursor.
local function open(e: Editor, clip: objects.Clip)
  local ok, why: boolean, string
  if editor.focused() then
    ok, why = editor.switch(e.name)
  else
    ok, why = editor.open(clip, e.name)
  end
  if not ok then
    return paw.notify(why, "warn")
  end
  paw.notify(clip.name .. " in " .. e.title)
end

--- The line of an editor in the picker: its title, its name, its place,
--- and whether it is the default of the kind.
local function line_of(e: Editor, kind: string): string
  local default = editor.default(kind)
  local marks: {string} = {e.name}
  if e.placement ~= "view" then
    marks[#marks + 1] = e.placement as string
  end
  if default and default.name == e.name then
    marks[#marks + 1] = "default"
  end
  return e.title .. "  (" .. table.concat(marks, ", ") .. ")"
end

--- Open the editor `name` on the subject clip, or with no name a picker of
--- the editors of its kind.
function M.run(name?: string)
  local clip = subject_clip()
  if not clip then
    return paw.notify("no clip under the cursor to open in an editor", "warn")
  end
  local kind = clip.kind as string
  if name then
    local e = editor.get(name)
    if not e then
      return paw.notify("no editor " .. name .. ": `:editor` lists those of " .. kind .. " clips", "warn")
    end
    return open(e, clip)
  end
  local list = editor.list(kind)
  if #list == 0 then
    return paw.notify("no editor for " .. kind .. " clips", "warn")
  end
  local source: contracts.PickSource<Editor> = {
    title = "Editors of " .. kind .. " clips",
    items = list,
    format = function(e: Editor): string return line_of(e, kind) end,
    primary = function(e: Editor): string return e.name end,
    on_choose = function(e: Editor) open(e, clip) end,
  }
  paw.pick(source)
end

command.define(
  "editor",
  function(ctx: command.Context): command.Result M.run(ctx.args[1] as string) end,
  {
    desc = "Open the clip in an editor of its kind: `editor pianoroll`; without a name, a picker of its editors",
    key = "<leader>ve",
    hint = "Show the clip in another editor of its kind, in this window",
    complete = function(): {string}
      local clip = subject_clip()
      local out: {string} = {}
      for _, e in ipairs(clip and editor.list(clip.kind as string) or {}) do
        out[#out + 1] = e.name
      end
      return out
    end,
  }
)

return M
