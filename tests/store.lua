local T = ...
local test, eq = T.test, T.eq
local api = paw.api

local function mkdir(path) os.execute("mkdir -p '" .. path .. "'") end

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
  mkdir(ext .. "/templates/groove")
  T.write_file(ext .. "/init.lua", "")
  T.write_file(ext .. "/templates/groove/swing.json", "ext swing")
  T.write_file(ext .. "/templates/groove/shuffle.json", "ext shuffle")
  local user = paw.store.user_dir() .. "/groove"
  mkdir(user)
  T.write_file(user .. "/swing.json", "user swing")
  T.after(function()
    os.remove(user .. "/swing.json")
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
