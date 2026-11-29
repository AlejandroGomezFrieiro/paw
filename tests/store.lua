local T = ...
local test, eq = T.test, T.eq
local api = paw.api

local function names(list)
  local out = {}
  for i, t in ipairs(list) do
    out[i] = t.name .. " " .. t.layer .. " " .. t.origin
  end
  return out
end

test("store: the four layers of a kind, nearer first, and an extension's go when it unloads", function()
  T.fresh()
  local ext = T.scratch .. "/store-ext/riffs"
  api.fs_mkdir(ext .. "/templates/groove")
  T.write_file(ext .. "/init.lua", "")
  T.write_file(ext .. "/templates/groove/swing.json", "ext swing")
  T.write_file(ext .. "/templates/groove/shuffle.json", "ext shuffle")
  local user = paw.store.user_dir() .. "/groove"
  api.fs_mkdir(user)
  T.write_file(user .. "/swing.json", "user swing")
  T.after(function()
    api.fs_remove(user)
    api.fs_remove(T.scratch .. "/store-ext")
    paw.ext.unload("riffs")
    paw.store.provided:remove("groove/straight.json")
  end)
  paw.store.provide("groove", "straight.json", "paw straight")
  paw.store.write("groove", "swing.json", "project swing")
  paw.ext.load(ext)
  eq(names(paw.store.list("groove")), {
    "swing project project",
    "swing user user",
    "shuffle extension riffs",
    "swing extension riffs",
    "straight bundled paw",
  }, "each template of each layer, nearer first")
  local function wins(name) return paw.store.read(paw.store.find("groove", name)) end
  eq(
    { wins("swing"), wins("shuffle"), wins("straight") },
    { "project swing", "ext shuffle", "paw straight" },
    "the nearer wins"
  )
  eq(paw.store.read(paw.store.find("groove", "swing", nil, "user")), "ext swing", "after the user's: the extension's")
  paw.ext.unload("riffs")
  eq(names(paw.store.list("groove")), {
    "swing project project",
    "swing user user",
    "straight bundled paw",
  }, "the extension's go with it")
end)

test("store: a template written in the project is one undo step and is saved in its folder", function()
  T.fresh()
  local dir = T.scratch .. "/store-song"
  T.after(function() api.fs_remove(dir) end)
  api.project_save(dir)
  T.keys(':lua paw.store.write("groove", "mine.json", "one")<CR>')
  T.keys(':lua paw.store.write("groove", "mine.json", "two")<CR>')
  eq(api.section_list("templates/groove"), { "templates/groove/mine.json" }, "the project has it")
  T.keys("u")
  eq(api.section_get("templates/groove/mine.json"), "one", "u takes the second write back")
  T.keys("u")
  eq(api.section_get("templates/groove/mine.json"), nil, "and the first")
  T.keys("<C-r>")
  T.keys(":w<CR>")
  eq(T.read_file(dir .. "/templates/groove/mine.json"), "one", "the save writes it")
  T.fails(function() paw.store.write("groove", "../mine.json", "x") end, "a file name with no folder", "no path")
  T.fails(function() api.section_set("parts/x/y", "x") end, "a section is under ext/<name>/", "only sections")
end)

test("store: the user folder is paw.opt.templates_dir", function()
  T.fresh()
  local dir = T.scratch .. "/store-user"
  T.after(function()
    paw.opt.templates_dir = ""
    api.fs_remove(dir)
  end)
  eq(paw.store.user_dir():sub(-10), "/templates", "by default: the data folder")
  paw.opt.templates_dir = dir
  eq(paw.store.user_dir(), dir, "the option puts it elsewhere")
  paw.store.write("groove", "mine.json", "user mine", "user")
  eq(T.read_file(dir .. "/groove/mine.json"), "user mine", "a write goes there")
  eq(names(paw.store.list("groove")), { "mine user user" }, "and the list reads it")
end)

test("store: a template cannot be the file and the folder of two sections", function()
  T.fresh()
  paw.store.write("groove", "mine", "a file")
  T.fails(
    function() api.section_set("templates/groove/mine/deeper.json", "x") end,
    "a file and a folder of it at once",
    "a file under a file"
  )
  api.section_set("ext/a/b/c", "x")
  T.fails(function() api.section_set("ext/a/b", "y") end, "a file and a folder of it at once", "a file over a folder")
  eq(api.section_list("ext/a"), { "ext/a/b/c" }, "the project kept what it had")
  T.keys("u")
  eq(api.section_get("ext/a/b/c"), nil, "u takes back the one write that worked")
  T.keys("u")
  eq(api.section_get("templates/groove/mine"), nil, "and the first")
end)
