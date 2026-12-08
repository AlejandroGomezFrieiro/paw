local type contracts = require("paw.contracts")
local type types = require("paw.types")

local type PitchFolds = contracts.PitchFolds

--- One row: a pitch, or a gap row of `count` hidden pitches from `pitch` down.
local record Row
  pitch: integer
  count: integer
end

--- The rows that show, from pitch 127 down (`list`), the row of each pitch
--- that shows or is in a gap row (`index`), and how many gap rows there are.
local record Rows
  list: {Row}
  index: {integer: integer}
  gaps: integer
end

--- `paw.roll_rows`: the rows of pitch of the piano roll, and the folds of
--- each window that hide the empty ones. A run of three hidden pitches or
--- more shows as one gap row (`┄3`), but in a fold of `zM`. A pitch that
--- has a note always shows. The folds are view state, as the vertical zoom
--- (paw/vzoom.tl): the kernel keeps them for each window
--- (`paw.view_state.roll_folds`), a change is never an undo step, and the
--- project's screen (`screen.json`) keeps them. The kernel makes the rows
--- of each window by the same rules (crates/paw-core/src/rows/pitch.rs),
--- and `paw.roll_window.map` reads them; `rows` here serves the fit.
---   paw.roll_rows.rows(folds, used)   -- the rows that show, from pitch 127 down
---   paw.roll_rows.fit(used, 20)       -- the folds that fit the notes in 20 rows
local record M
  type Row = Row
  type Rows = Rows
end

--- The smallest run of hidden pitches that shows as a gap row.
local GAP = 3

local function set_of(list: {integer}): {integer: boolean}
  local out: {integer: boolean} = {}
  for _, v in ipairs(list or {}) do
    out[v] = true
  end
  return out
end

local function list_of(set: {integer: boolean}): {integer}
  local out: {integer} = {}
  for p = 127, 0, -1 do
    if set[p] then
      out[#out + 1] = p
    end
  end
  return out
end

--- The pitch whose row shows when the folds hide every row.
local ALWAYS = 60

--- The rows of a window with `folds` (nil: all open), the pitches with a
--- note in `used`. The list always has one row at least: when the folds
--- hide every pitch, the row of C4 shows.
function M.rows(folds: PitchFolds, used: {integer: boolean}): Rows
  local hidden = set_of(folds and folds.hidden)
  local bare = folds and folds.mode == "zM"
  local out: Rows = {list = {}, index = {}, gaps = 0}
  local p = 127
  while p >= 0 do
    if not hidden[p] or used[p] then
      out.list[#out.list + 1] = {pitch = p, count = 1}
      out.index[p] = #out.list
      p = p - 1
    else
      local top = p
      while p >= 0 and hidden[p] and not used[p] do
        p = p - 1
      end
      local count = top - p
      if not bare and count >= GAP then
        out.list[#out.list + 1] = {pitch = top, count = count}
        out.gaps = out.gaps + ((top < 127 and p >= 0) and 1 or 0)
        for q = top, p + 1, -1 do
          out.index[q] = #out.list
        end
      end
    end
  end
  if #out.list == 0 then
    out.list[1] = {pitch = ALWAYS, count = 1}
    out.index[ALWAYS] = 1
  end
  return out
end

--- The lowest and highest pitch of `used`.
local function bounds(used: {integer: boolean}): integer, integer
  local lo, hi: integer, integer
  for p in pairs(used) do
    lo, hi = math.min(lo or p, p), math.max(hi or p, p)
  end
  return lo, hi
end

--- The runs of empty pitches between `lo` and `hi`: `{ top, count }` each.
local function runs(used: {integer: boolean}, lo: integer, hi: integer): {Row}
  local out: {Row} = {}
  local p = hi
  while p >= lo do
    if used[p] then
      p = p - 1
    else
      local top = p
      while p >= lo and not used[p] do
        p = p - 1
      end
      out[#out + 1] = {pitch = top, count = top - p}
    end
  end
  return out
end

--- Every pitch without a note hidden, in a fold of `mode`.
local function hide_empty(used: {integer: boolean}, mode: types.PitchFoldMode): PitchFolds
  local hidden: {integer: boolean} = {}
  for p = 0, 127 do
    hidden[p] = not used[p] or nil
  end
  return {mode = mode, hidden = list_of(hidden)}
end

--- The folds that fit the notes of `used` in `room` rows, nil when they fit
--- open. First the range with a row more above and below, open. Then the
--- range with its longest runs of empty rows folded, one by one, until it
--- fits. Then every empty row hidden, the runs of three or more as gap rows.
--- Rows that still do not fit scroll.
function M.fit(used: {integer: boolean}, room: integer): PitchFolds
  local lo, hi = bounds(used)
  if not lo then
    return nil
  end
  local need = math.min(127, hi + 1) - math.max(0, lo - 1) + 1
  if need <= room then
    return nil
  end
  local gaps = runs(used, lo, hi)
  table.sort(gaps, function(a: Row, b: Row): boolean return a.count > b.count end)
  local hidden: {integer: boolean} = {}
  for _, run in ipairs(gaps) do
    if need <= room then
      break
    end
    for q = run.pitch, run.pitch - run.count + 1, -1 do
      hidden[q] = true
    end
    need = need - run.count + (run.count >= GAP and 1 or 0)
  end
  if need <= room then
    return {mode = "fit", hidden = list_of(hidden)}
  end
  return hide_empty(used, "fit")
end

--- `zM`: every empty row hidden, without gap rows.
function M.close_all(used: {integer: boolean}): PitchFolds
  return hide_empty(used, "zM")
end

--- `zK`: the rows of the scale of `key` (its tonic `root` and its `steps`
--- above it) and the rows with notes; the others hidden.
function M.scale(used: {integer: boolean}, root: integer, steps: {integer}): PitchFolds
  local in_scale = set_of(steps)
  local hidden: {integer: boolean} = {}
  for p = 0, 127 do
    hidden[p] = not used[p] and not in_scale[(p - root) % 12] or nil
  end
  return {mode = "zK", hidden = list_of(hidden)}
end

--- `za` at `pitch`: a gap row opens; on an empty row, its run of empty rows
--- folds into a gap row, when the run is long enough for one. Gives the new folds and what changed, or nil and why not.
function M.toggle(folds: PitchFolds, used: {integer: boolean}, pitch: integer): PitchFolds, string
  local hidden = set_of(folds and folds.hidden)
  local mode: types.PitchFoldMode = folds and folds.mode or "fit"
  local rows = M.rows(folds, used)
  local row = rows.list[rows.index[pitch] or 0]
  if row and row.count > 1 then
    for q = row.pitch, row.pitch - row.count + 1, -1 do
      hidden[q] = nil
    end
    return {mode = mode, hidden = list_of(hidden)}, string.format("opened %d rows", row.count)
  end
  if used[pitch] then
    return nil, "za folds a run of empty rows, or opens a gap row: this row has notes"
  end
  local top, bottom = pitch, pitch
  while top < 127 and not used[top + 1] and not hidden[top + 1] do
    top = top + 1
  end
  while bottom > 0 and not used[bottom - 1] and not hidden[bottom - 1] do
    bottom = bottom - 1
  end
  if top - bottom + 1 < GAP then
    return nil, string.format("za folds a run of %d empty rows or more, and this run has %d", GAP, top - bottom + 1)
  end
  for q = bottom, top do
    hidden[q] = true
  end
  return {mode = mode, hidden = list_of(hidden)}, string.format("folded %d empty rows", top - bottom + 1)
end

--- What the header of the roll says of the folds: `fit, 2 gaps`, `zM`,
--- `zK`; nil when all rows are open.
function M.label(folds: PitchFolds, rows: Rows): string
  if not folds or #folds.hidden == 0 then
    return nil
  end
  if folds.mode ~= "fit" then
    return folds.mode
  end
  if rows.gaps == 0 then
    return "fit"
  end
  return string.format("fit, %d gap%s", rows.gaps, rows.gaps == 1 and "" or "s")
end

return M
