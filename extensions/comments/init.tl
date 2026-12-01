--- comments: a kind of clip that holds comments in words, each at a beat
--- of the clip, and a kind of part whose clips are of that kind. It is
--- the smallest kind of clip: data only, a look, `K` and an editor. The
--- clips make no sound, so a project plays the same without the
--- extension, and the clips keep their comments.
local type contracts = paw.contracts
local type Clip = paw.contracts.ClipHandle

--- One comment: its beat from the start of the clip, and its words.
local record Comment
  at: number
  text: string
end

--- The data of a clip of comments, in the order of their beats.
local record Data
  comments: {Comment}
end

local function sorted(list: {Comment}): {Comment}
  table.sort(list, function(a: Comment, b: Comment): boolean return a.at < b.at end)
  return list
end

local function comments_of(clip: Clip): {Comment}
  local data = clip:data() as Data
  return data and data.comments or {}
end

local function count_words(n: integer): string
  return n == 1 and "1 comment" or (n .. " comments")
end

--- Add a comment with `text` at the cursor's beat in `clip`, as one undo
--- step, and say what was done.
local function add(clip: Clip, text: string)
  local info = clip:get()
  local at = math.max(0, math.min(info.length, paw.cursor.beat - info.start))
  local list = comments_of(clip)
  list[#list + 1] = {at = at, text = text}
  clip:set_data({comments = sorted(list)} as Data)
  paw.notify("comment at " .. paw.time.format(info.start + at) .. ": " .. text)
end

local kind: contracts.ClipKind<Data> = {
  title = "Comments clip",
  letter = "C",
  serialize = function(data: Data): contracts.KindJson
    local out: {contracts.KindJson} = {}
    for i, c in ipairs(data.comments) do
      out[i] = {at = c.at, text = c.text} as contracts.KindJson
    end
    return {comments = out} as contracts.KindJson
  end,
  deserialize = function(stored: contracts.KindJson): Data, string
    local t = stored as {string: {{string: number | string}}}
    if type(t) ~= "table" then
      return nil, "the data of a comments clip is a table"
    end
    local list: {Comment} = {}
    for i, c in ipairs(t.comments or {}) do
      list[i] = {at = tonumber(c.at) or 0, text = tostring(c.text or "")}
    end
    return {comments = sorted(list)}
  end,
  create = function(_: contracts.ClipKindArgs): Data, string return {comments = {}} end,
  check = function(data: Data): string
    if type(data.comments) ~= "table" then
      return "a comments clip has a list of comments"
    end
  end,
  describe = function(clip: Clip): string
    local list = comments_of(clip)
    if #list == 0 then
      return "no comments: Enter adds one"
    end
    return count_words(#list) .. ", the first: " .. list[1].text
  end,
  look = function(clip: Clip, ctx: contracts.ClipLookContext): contracts.ClipLook
    local list = comments_of(clip)
    local marks: {contracts.ClipMark} = {}
    for i, c in ipairs(list) do
      marks[i] = {at = c.at, text = "▸" .. c.text}
    end
    return {label = ctx.label .. " · " .. count_words(#list), marks = marks}
  end,
  editor = function(clip: Clip): boolean
    paw.ui.input(
      {prompt = "Comment: ", label = "Add a comment at the cursor"},
      function(text: string)
        if text ~= "" then
          add(clip, text)
        end
      end
    )
    return true
  end,
}
paw.kinds.define("clip", "comments", kind as contracts.Kind)

paw.kinds.define(
  "part", "comments", {title = "Comments part", letter = "C", clip_kind = "comments"} as contracts.PartKind
)

paw.command(
  "comments.add",
  function(ctx: paw.commands.Context)
    local clip = paw.cursor.clip()
    local found = clip and clip:get()
    if not (found and found.kind == "comments") then
      error("put the cursor on a comments clip first: `:part.add comments`, then `m` in insert mode", 0)
    end
    local text = table.concat(ctx.args as {string}, " ")
    if text == "" then
      error("say the words of the comment: `:comments.add check the bass`", 0)
    end
    add(clip, text)
  end,
  {desc = "Add a comment at the cursor on the comments clip under it: `comments.add check the bass`"}
)
