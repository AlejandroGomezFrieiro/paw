-- Small helpers with no dependencies on the rest of the runtime.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")

local record M
  --- Data as Lua holds it: text, a number, a boolean, or a table of them.
  type Data = string | number | boolean | {Data: Data}

  --- An entry of a list that `by_order` sorts: its key and its place.
  --- `paw.contracts.OwnedEntry` is one.
  interface Ordered
    key: string
    order: integer
  end

  FADER_MIN: number
  FADER_MAX: number
end

local type types = require("paw.types")
local type Data = M.Data

--- A pattern of a name: the text that it looks for, in lower case, and the
--- ends of the name that hold it.
local record NamePattern
  text: string
  head: boolean
  tail: boolean
end

--- The keys of a table, sorted: numbers by value, texts in byte order,
--- and other keys by their text.
function M.sorted_keys(t: {Data: Data}): {Data}
  local keys: {Data} = {}
  for k in pairs(t) do
    keys[#keys + 1] = k
  end
  table.sort(
    keys,
    function(a: Data, b: Data): boolean
      if a is number and b is number then
        return a < b
      end
      if a is string and b is string then
        return a < b
      end
      return tostring(a) < tostring(b)
    end
  )
  return keys
end

--- The integer keys of a table, in ascending order. A loop over a set of ids
--- uses it, so that the order of its effects does not depend on the table.
function M.sorted_ids<V>(t: {integer: V}): {integer}
  local ids: {integer} = {}
  for id in pairs(t) do
    ids[#ids + 1] = id
  end
  table.sort(ids)
  return ids
end

--- Render any value as readable Lua-like text.
function M.inspect<T>(value: T, indent?: string, seen?: {Data: boolean}): string
  indent, seen = indent or "", seen or {}
  if value is string then
    return string.format("%q", value)
  end
  if not (value is {Data: Data}) then
    return tostring(value)
  end
  local t = value as {Data: Data}
  if seen[t] then
    return "<cycle>"
  end
  seen[t] = true
  if next(t) == nil then
    return "{}"
  end
  local parts, inner = {}, indent .. "  "
  local list = t as {Data}
  local n = #list
  for i = 1, n do
    parts[#parts + 1] = inner .. M.inspect(list[i], inner, seen)
  end
  for _, k in ipairs(M.sorted_keys(t)) do
    if not (k is number and k >= 1 and k <= n and k % 1 == 0) then
      local key = k is string and k:match("^[%a_][%w_]*$") and k or "[" .. M.inspect(k) .. "]"
      parts[#parts + 1] = inner .. key .. " = " .. M.inspect(t[k], inner, seen)
    end
  end
  seen[t] = nil
  return "{\n" .. table.concat(parts, ",\n") .. "\n" .. indent .. "}"
end

--- `v`, kept between `lo` and `hi`.
function M.clamp(v: number, lo: number, hi: number): number
  if v < lo then
    return lo
  end
  if v > hi then
    return hi
  end
  return v
end

--- A path as typed, with `~` at its start for the home folder, as a shell
--- reads it: `~/mix.wav`. Every command that takes a file name reads it so.
function M.expand_path(path: string): string
  if not (path is string) then
    return path
  end
  if path == "~" or path:sub(1, 2) == "~/" then
    return (os.getenv("HOME") or "~") .. path:sub(2)
  end
  return path
end

--- A path with the home folder as `~` at its start, for a message: the
--- other way of `expand_path`.
function M.tilde(path: string): string
  local home = os.getenv("HOME")
  if home and home ~= "" and home ~= "/" and path:sub(1, #home + 1) == home .. "/" then
    return "~" .. path:sub(#home + 1)
  end
  return path
end

--- The path of a new empty file in the temporary folder: `$TMPDIR`, or
--- `/tmp` when it is not set. The kernel makes the file in one exclusive
--- step, so two callers never get the same one. An error comes back when
--- the folder cannot be written, and its message names the folder and the
--- reason. Lua's `os.tmpname` always uses `/tmp`, which a program that runs
--- in a sandbox can not write. The caller removes the file.
function M.tmpname(): string
  local ok, path = pcall(api.fs_tmpname) as (boolean, string)
  if not ok then
    local why = (tostring(path):match("^[^\n]*"):gsub("^runtime error: ", ""))
    error("cannot make a temporary file in " .. why, 2)
  end
  return path
end

--- Write `data` to the file `path` through the kernel, in place of what is
--- there: the file holds the old bytes or all of the new ones at each
--- moment, and paw does not ask about the change as one made outside it.
--- Gives true, or nil and the reason without the path.
function M.write_file(path: string, data: string): boolean, string
  local ok, err = pcall(api.fs_write, path, data) as (boolean, string)
  if ok then
    return true
  end
  local why = tostring(err):match("^[^\n]*"):gsub("^runtime error: ", "")
  local prefix = path .. ": "
  if why:sub(1, #prefix) == prefix then
    why = why:sub(#prefix + 1)
  end
  return nil, why
end

-- The travel of a fader and a send: -60 to +6 dB. A level typed
-- (`grv`) can go past it, as far as the engine's own limits, -120 to
-- +24 dB.
M.FADER_MIN, M.FADER_MAX = -60, 6

--- The level a fader goes to from `now` when it is moved to `want`: in its
--- travel (`lo` to `hi`, the fader's when not given), but never back past
--- where it is. A part at +10 dB that is turned down goes to +9, not to
--- the top of the travel.
function M.fader_db(now: number, want: number, lo?: number, hi?: number): number
  lo, hi = lo or M.FADER_MIN, hi or M.FADER_MAX
  now = now or 0
  if want > now then
    return math.min(want, math.max(hi, now))
  end
  return math.max(want, math.min(lo, now))
end

--- `v` rounded to the nearest multiple of `step` (1).
function M.round(v: number, step?: number): number
  step = step or 1
  return math.floor(v / step + 0.5) * step
end

--- An amount with its word, in the plural unless it is 1:
--- `paw.util.amount(1, "beat")` is "1 beat", `paw.util.amount(0.5, "beat")`
--- is "0.5 beats".
function M.amount(n: number, word: string): string
  return api.amount(n, word)
end

--- A deep copy of a value: tables are copied all the way down (their
--- metatables are not), anything else is given back as it is.
function M.copy<T>(value: T): T
  if not (value is {Data: Data}) then
    return value
  end
  local out: {Data: Data} = {}
  for k, v in pairs(value as {Data: Data}) do
    out[k] = M.copy(v)
  end
  return out as T
end

--- Shallow copy with the fields of `extra` laid over it.
function M.merge<K, V>(base: {K: V}, extra: {K: V}): {K: V}
  local out: {K: V} = {}
  for k, v in pairs(base or {}) do
    out[k] = v
  end
  for k, v in pairs(extra or {}) do
    out[k] = v
  end
  return out
end

--- A copy of a table one level deep: the copy holds the same values,
--- and a table in it is the same table. Anything else is given back as
--- it is.
function M.shallow_copy<T>(value: T): T
  if not (value is {Data: Data}) then
    return value
  end
  local out: {Data: Data} = {}
  for k, v in pairs(value as {Data: Data}) do
    out[k] = v
  end
  return out as T
end

--- Text in single quotes for a shell command, so that the shell reads
--- it as one word: `paw.util.shell_quote("it's")` is `'it'\''s'`.
function M.shell_quote(text: string): string
  return "'" .. tostring(text):gsub("'", "'\\''") .. "'"
end

--- The folder of a path: `paw.util.dirname("/a/b.wav")` is `/a`. A path
--- with no `/` gives `.`, and a file at the top gives `/`.
function M.dirname(path: string): string
  local dir = path:match("^(.*)/[^/]*$")
  if not dir then
    return "."
  end
  return dir == "" and "/" or dir
end

--- The last name of a path: `paw.util.basename("/a/b.wav")` is `b.wav`.
function M.basename(path: string): string
  return path:match("([^/]+)$") or path
end

--- True when `get(id)` does not raise an error:
--- `paw.util.exists(paw.api.part_get, id)` is true for a part that is
--- there. A nil `id` gives false.
function M.exists<T>(get: function(integer): T, id: integer): boolean
  return id ~= nil and (pcall(get, id))
end

--- Raise `text`, with `...` put in it as `string.format` does, as an
--- error with no file and line in its message. paw shows the text as it
--- is.
function M.fail(text: string, ...: string | number)
  if select("#", ...) == 0 then
    error(text, 0)
  end
  error(string.format(text, ...), 0)
end

--- Cut or pad text to exactly `width` columns.
function M.fit(text: string | number, width: integer): string
  local str = tostring(text)
  local have = api.str_width(str)
  if have <= width then
    return str .. string.rep(" ", width - have)
  end
  local out, used = {}, 0
  for ch in str:gmatch("[%z\1-\127\194-\244][\128-\191]*") do
    local w = api.str_width(ch)
    if used + w > width - 1 then
      break
    end
    out[#out + 1], used = ch, used + w
  end
  local ellipsis = paw.draw and paw.draw.g.ellipsis or "…"
  return table.concat(out) .. ellipsis .. string.rep(" ", width - used - 1)
end

--- Cut text to at most `width` columns, with no padding and no ellipsis. A
--- wide character that does not fit whole is left out.
function M.cut(text: string | number, width: integer): string
  local out, used = {}, 0
  for ch in tostring(text):gmatch("[%z\1-\127\194-\244][\128-\191]*") do
    used = used + api.str_width(ch)
    if used > width then
      break
    end
    out[#out + 1] = ch
  end
  return table.concat(out)
end

--- The order of the entries that extensions add to a list of keys (the
--- pencil's keys, the insert kinds): by `order`, then by key.
function M.by_order(a: M.Ordered, b: M.Ordered): boolean
  if a.order ~= b.order then
    return a.order < b.order
  end
  return a.key < b.key
end

--- The items of a list in words: `A, B and C`. Of more than `most`
--- items, the first `most` and the count of the rest: `A, B and 4 more`.
function M.listed(items: {string}, most: integer): string
  local each: {string} = {}
  for i = 1, math.min(#items, most) do
    each[i] = items[i]
  end
  if #items > most then
    each[#each + 1] = string.format("%d more", #items - most)
  end
  if #each < 2 then
    return each[1] or ""
  end
  local last = table.remove(each)
  return table.concat(each, ", ") .. " and " .. last
end

--- Read a pattern of a name.
local function name_pattern(pattern: string): NamePattern
  local head = pattern:sub(1, 1) == "^"
  local body = head and pattern:sub(2) or pattern
  local tail = body:sub(-1) == "$" and #body:sub(1, -2):match("\\*$") % 2 == 0
  body = tail and body:sub(1, -2) or body
  return {text = body:gsub("\\([\\^$])", "%1"):lower(), head = head, tail = tail}
end

--- Where the pattern `pattern` is found in `name`: the first and the last
--- byte, or nil. `/`, `:t/.../` and a `name:` term read a name this way. The
--- text is found anywhere in the name, without regard to case. As in Vim,
--- `^` at the start holds it to the start of the name and `$` at the end
--- holds it to the end, and `\^`, `\$` and `\\` are those characters.
function M.find_name(pattern: string, name: string): integer, integer
  local p = name_pattern(pattern)
  local lower = name:lower()
  local from: integer
  if p.tail then
    from = #lower - #p.text + 1
    if from < 1 or lower:sub(from) ~= p.text or (p.head and from ~= 1) then
      return nil
    end
  elseif p.head then
    from = lower:sub(1, #p.text) == p.text and 1 or nil
  else
    from = lower:find(p.text, 1, true)
  end
  if not from then
    return nil
  end
  return from, from + #p.text - 1
end

--- The pattern that finds the text `name` and reads none of its characters
--- as an anchor.
function M.escape_name(name: string): string
  local out = name:gsub("\\", "\\\\"):gsub("^%^", "\\^"):gsub("%$$", "\\$")
  return out
end

--- The parts of `parts` and the clips on them whose names the pattern
--- finds, as `paw.api.name_find` gives them.
function M.name_hits(parts: {integer}, pattern: string): {types.NameHit}
  local p = name_pattern(pattern)
  if not (p.head or p.tail) then
    return api.name_find(parts, p.text)
  end
  local hits: {types.NameHit} = {}
  for row, id in ipairs(parts) do
    if M.find_name(pattern, api.part_get(id).name) then
      hits[#hits + 1] = {row = row}
    end
    for _, clip in ipairs(api.clip_words(id)) do
      if M.find_name(pattern, clip.name) then
        hits[#hits + 1] = {row = row, start = clip.start}
      end
    end
  end
  return hits
end

--- Break text into lines of at most `width` columns, at spaces. A word
--- wider than `width` gets a line of its own. Empty text gives one empty
--- line.
function M.wrap(text: string, width: integer): {string}
  local out: {string} = {}
  local line = ""
  for word in text:gmatch("%S+") do
    if line ~= "" and api.str_width(line .. " " .. word) > width then
      out[#out + 1], line = line, word
    else
      line = line == "" and word or line .. " " .. word
    end
  end
  out[#out + 1] = line
  return out
end

return M
