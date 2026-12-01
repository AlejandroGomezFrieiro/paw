local T = ...
local test, eq = T.test, T.eq
local api = paw.api

local function comments_clip()
  T.fresh()
  paw.ext.load("extensions/comments")
  T.after(function()
    if paw.ext.loaded.comments then paw.ext.unload("comments") end
  end)
  T.start()
  T.keys(":part.add comments<CR>")
  T.keys(":clip.add length=32<CR>")
  local part = paw.cursor.part_id()
  return part, api.clip_list(part)[1]
end

test("comments: a comments clip shows its comments, K describes it and Enter adds one", function()
  local part, clip = comments_clip()
  eq(clip.kind, "comments", "clip.add on a comments part makes a comments clip")
  T.keys("<CR>")
  T.keys("check the bass<CR>")
  local screen = T.screen()
  eq(screen:find("1 comment", 1, true) ~= nil, true, "the label counts the comments: " .. screen)
  eq(screen:find("▸check the bass", 1, true) ~= nil, true, "the comment is drawn at its beat")
  T.keys("K")
  eq(T.hover_text():find("Comments clip · 1 comment, the first: check the bass", 1, true) ~= nil, true, "K")
  T.keys("<Esc>")
  T.keys(":comments.add louder<CR>")
  eq(#paw.clip(clip.id):data().comments, 2, "comments.add adds another")
  T.keys("u")
  eq(#paw.clip(clip.id):data().comments, 1, "one u takes it back")
  eq(#api.clip_list(part), 1, "and the clip stays")
end)

test("comments: without the extension the clip keeps its comments and says its kind", function()
  local _, clip = comments_clip()
  T.keys(":comments.add intro<CR>")
  paw.ext.unload("comments")
  eq(paw.clip_kinds.describe(clip.id), "comments (no extension here defines it)", "K says the kind")
  eq(paw.clip(clip.id):data().comments[1].text, "intro", "the data stays")
  eq(T.screen():find("?comments", 1, true) ~= nil, true, "it draws as unknown")
end)
