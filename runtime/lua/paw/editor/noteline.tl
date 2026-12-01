local api = require("paw.api")
local util = require("paw.util")
local note_data = require("paw.note_data")
local clip_moves = require("paw.clip_moves")
local lanes = require("paw.editor.lanes")
local controls = require("paw.editor.controls")
local type contracts = require("paw.contracts")
local type objects = require("paw.objects")
local type types = require("paw.types")

local type Lane = contracts.EditorLane
local type Context = lanes.Context
local type Field = note_data.Field

--- `paw.editor.noteline`: the note line of the editors of notes, a lane of
--- one row with each field of the note at the cursor (`paw.note_data`:
--- pitch, start, length, velocity, lyric), the fields of the controls of
--- the producer that sings the clip (`paw.editor.controls`: values,
--- records, phonemes), then its own pitch bend. The
--- lane keeps the field that has the cursor (`lane.field`), so each
--- window has its own. An editor draws the line with `draw` and gives
--- the keys of the lane that change the field.
local record M
  --- What the line says when no note is at the cursor.
  NO_NOTE: string
end

M.NO_NOTE = "no note at the cursor: `w` goes to the next note"

--- The fields of the note line for the notes of `clip`: the fields of
--- every note (`paw.note_data`), then those of the singer of the clip.
function M.fields(clip: objects.Clip): {Field}
  local out: {Field} = {}
  for i, f in ipairs(note_data.fields) do
    out[i] = f
  end
  local info = clip and clip:get()
  for _, f in ipairs(controls.fields(controls.singer(info))) do
    out[#out + 1] = f
  end
  return out
end

--- The place of the field that has the cursor in the note line `lane`,
--- among `fields`.
function M.index(lane: Lane, fields: {Field}): integer
  return util.clamp(lane.field or 1, 1, #fields) as integer
end

--- The field that has the cursor in the note line `lane`, for the notes
--- of `clip`.
function M.field(lane: Lane, clip: objects.Clip): Field
  local fields = M.fields(clip)
  return fields[M.index(lane, fields)]
end

--- Move the cursor of the note line `lane` `by` fields to the right (to
--- the left when negative), as far as the first or the last field of the
--- notes of `clip`. Gives the field that has it then.
function M.step(lane: Lane, by: integer, clip: objects.Clip): Field
  local fields = M.fields(clip)
  lane.field = util.clamp(M.index(lane, fields) + by, 1, #fields) as integer
  api.ui_redraw()
  return fields[lane.field]
end

--- The note at the cursor, in the beats of its clip, and its clip.
local function note_of(ctx: Context): types.Note, objects.Clip
  local portion = ctx.under_portion
  if not (portion and ctx.under_place) then
    return nil
  end
  local note = portion.clip:notes()[ctx.under_place]
  return note, note and portion.clip
end

--- Draw the note line: each field of the note at the cursor that has a
--- value, the field with the cursor lit while the lane has the keys, then
--- the note's own pitch bend.
function M.draw(ctx: Context): string
  local note, clip = note_of(ctx)
  if not note then
    ctx.buf:text(0, 0, util.fit(M.NO_NOTE, ctx.width), "Faint")
    return nil
  end
  local x = 1
  local fields = M.fields(clip)
  local chosen = M.index(ctx.lane, fields)
  for i, f in ipairs(fields) do
    local text = f.text(note, clip)
    if text ~= "" or (ctx.focused and i == chosen) then
      if x > 1 then
        ctx.buf:text(x, 0, "·", "Faint")
        x = x + 2
      end
      local shown = text ~= "" and text or f.key .. "?"
      ctx.buf:text(x, 0, shown, ctx.focused and i == chosen and "RollCursor" or ctx.hue.fg)
      x = x + api.str_width(shown) + 1
    end
  end
  local bend = note_data.bend_text(clip_moves.own_bends(clip_moves.of(clip), note))
  if bend and x < ctx.width then
    ctx.buf:text(x, 0, util.fit("· pitch bend " .. bend, ctx.width - x), "Faint")
  end
  return nil
end

--- What `K` says in the note line `lane`: each field of `note` of `clip`,
--- the field with the cursor marked, and the keys.
function M.describe(lane: Lane, note: types.Note, clip: objects.Clip): contracts.Description
  local lines: contracts.Description = {only = true, title = "Note line"}
  if not note then
    lines[#lines + 1] = "  " .. M.NO_NOTE
    return lines
  end
  local fields = M.fields(clip)
  local chosen = M.index(lane, fields)
  for i, f in ipairs(fields) do
    local mark = i == chosen and "▸" or " "
    lines[#lines + 1] = string.format("  %s %-8s %s", mark, f.key, f.text(note, clip))
  end
  local readonly = fields[chosen] and fields[chosen].readonly
  if readonly then
    lines[#lines + 1] = "  " .. readonly
  end
  lines[#lines + 1] = "  `h` `l` choose a field, `+` `-` change it, `c` types it, `~` switches it"
  return lines
end

return M
