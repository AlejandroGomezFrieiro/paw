local type contracts = require("paw.contracts")
local type types = require("paw.types")
local type objects = require("paw.objects")
local lyrics = require("paw.lyrics")
local note_objects = require("paw.note_objects")

local api = paw.api
local tb = paw.textbuf

--- The lyric sheet of a clip, a text buffer: `:lyrics` opens
--- `paw://clip/<id>/lyrics`. Each line is one phrase
--- (`paw.opt.phrase_rest`), the words with `-` between their syllables
--- (`paw.lyrics`). A word across a phrase break ends its line with `-`.
--- The syllables that wait for a note are on the last line. `:w` puts
--- the syllables on the notes in time order as one undo step, and says
--- what it did. `:lyrics <text>` does the same with no sheet.
local record M
  --- The pattern of the name of a lyric sheet.
  PATTERN: string
  --- The name of the lyric sheet of the clip `id`.
  address: function(id: integer): string
end
M.PATTERN = "^paw://clip/(%d+)/lyrics$"

function M.address(id: integer): string
  return string.format("paw://clip/%d/lyrics", id)
end

--- The clip of a sheet by the id in its name, or nil and why.
local function clip_of(id: string): objects.Clip, string
  local n = math.tointeger(tonumber(id))
  local ok, c = pcall(api.clip_get, n) as (boolean, types.Clip)
  if not ok or not c then
    return nil, "no clip " .. tostring(id)
  end
  if c.kind ~= "midi" then
    return nil, "only the notes of a MIDI clip have lyrics: " .. c.name .. " is a clip of " .. c.kind
  end
  return paw.clip(n)
end

--- The lines of the sheet of `clip`: a line for each phrase, and a line
--- of the syllables that wait.
local function sheet(clip: objects.Clip): {string}
  local notes = lyrics.ordered(clip)
  local lines: {string} = {}
  for _, phrase in ipairs(note_objects.phrases(notes as {note_objects.Note}, paw.opt.phrase_rest)) do
    local syllables: {string} = {}
    for i, n in ipairs(phrase.notes) do
      syllables[i] = lyrics.shown(n as types.Note)
    end
    lines[#lines + 1] = lyrics.join(syllables)
  end
  local waiting = lyrics.waiting(clip:get())
  if #waiting > 0 then
    lines[#lines + 1] = lyrics.join(waiting)
  end
  return lines
end

--- A line of the sheet.
local record Line is contracts.TextItem
  text: string
end

local record Fields
  text: string
end

--- The text of the sheet as it is now, its lines in order.
local function text_of(changes: contracts.TextChanges<Fields>): string
  local rows: {string} = {}
  for i, line in ipairs(changes.lines) do
    rows[i] = line.fields.text
  end
  return table.concat(rows, "\n")
end

--- What the syllables of `text` change on the notes of `clip`, or nil
--- and why when they change nothing. The third value is true when the
--- text does not read.
local function placed_of(clip: objects.Clip, text: string): lyrics.Placed, string, boolean
  local syllables, bad = lyrics.split(text)
  if not syllables then
    return nil, bad, true
  end
  local placed = lyrics.place(clip, syllables)
  if #placed.changes == 0 and not placed.waiting_changed then
    return nil, clip:get().name .. ": the lyrics are the same"
  end
  return placed
end

--- What `placed` does to `clip`, in words.
local function said(clip: objects.Clip, placed: lyrics.Placed): string
  return clip:get().name .. ": " .. lyrics.describe(placed)
end

tb.kind(
  "lyrics",
  {
    pattern = M.PATTERN,
    gutter = false,
    direct = true,
    title = function(ctx: contracts.TextContext): string
      local clip = clip_of(ctx.args[1])
      return clip and "Lyrics of " .. clip:get().name or "Lyrics"
    end,
    hint = "a line for each phrase, `-` between the syllables of a word · `:w` puts them on the notes",
    read = function(ctx: contracts.TextContext): {Line}, string
      local clip, err = clip_of(ctx.args[1])
      if not clip then
        return nil, err
      end
      local out: {Line} = {}
      for i, text in ipairs(sheet(clip)) do
        out[i] = {id = i, text = text}
      end
      return out
    end,
    format = function(item: Line): {string} return {item.text} end,
    parse = function(text: string): Fields, string return {text = text} end,
    plan = function(changes: contracts.TextChanges<Fields>, ctx: contracts.TextContext): {contracts.PlanStep}, string
      local clip, err = clip_of(ctx.args[1])
      if not clip then
        return nil, err
      end
      local placed, why, wrong = placed_of(clip, text_of(changes))
      if wrong then
        return nil, why
      elseif not placed then
        return {}, why
      end
      return {
        {
          text = said(clip, placed),
          run = function() lyrics.apply(clip, placed) end,
        },
      }
    end,
  } as contracts.TextKind<Line, Fields>
)

--- The clip that `:lyrics` is about: the clip of the focused editor, else
--- the clip under the cursor.
local function here(): objects.Clip, string
  local editor = paw.editor.focused()
  if editor then
    local shown = editor:clip()
    return shown, not shown and "the editor shows no clip" or nil
  end
  local clip = paw.cursor.clip()
  return clip, not clip and "no clip under the cursor" or nil
end

paw.command(
  "lyrics",
  function(ctx: paw.commands.Context): paw.commands.Result
    local clip, why = here()
    if not clip then
      return paw.notify(why, "warn")
    end
    local given = ctx.args[1]
    local text = given ~= nil and tostring(given) or ""
    if text:match("^%s*$") then
      tb.open(M.address(clip.id))
      return
    end
    local placed, same, wrong = placed_of(clip, text)
    if not placed then
      return paw.notify(same, wrong and "warn" or nil)
    end
    api.undo_label("Lyrics of " .. clip:get().name)
    lyrics.apply(clip, placed)
    paw.notify(said(clip, placed))
  end,
  {
    raw = true,
    desc = "Edit the lyrics of the clip as text, a line for each phrase; `:lyrics <text>` puts the syllables of the text on its notes",
  }
)

return M
