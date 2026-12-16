-- What the core does once for many extensions: files without a shell, and
-- the codecs and helpers they share. Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api

test(
  "a button of a painted view takes a press of the pointer; what is not on a place goes to the view's pointer",
  function()
    local pressed, other = 0, 0
    local view = { hits = paw.canvas.hit_list() }
    function view:paint(g)
      self.hits:clear()
      paw.canvas.button(g:sub(10, 10, 200, 50), self.hits, 5, 5, "Press", function() pressed = pressed + 1 end)
    end
    function view:pointer() other = other + 1 end
    paw.ui.view("shared-hits", view)
    paw.canvas.paint("shared-hits", 300, 100)
    paw.canvas.pointer("shared-hits", { kind = "down", x = 20, y = 20, button = "left" })
    paw.canvas.pointer("shared-hits", { kind = "up", x = 20, y = 20, button = "left" })
    eq(pressed, 1, "the button, at its place in the sub-painter")
    paw.canvas.pointer("shared-hits", { kind = "down", x = 250, y = 80, button = "left" })
    eq(other, 1, "elsewhere, the view's pointer")
    eq(view.hits.list[1].label, "Press", "the button keeps its label")
    paw.ui.views:remove("shared-hits")
  end
)

test(
  "files without a shell: exists, a copy of a folder, removing what paw made, the free space, a program on the PATH",
  function()
    local dir = T.scratch .. "/shared-fs"
    api.fs_mkdir(dir .. "/a/b")
    local f = assert(io.open(dir .. "/a/b/x.txt", "w"))
    f:write("x")
    f:close()
    eq(api.fs_exists(dir .. "/a/b/x.txt"), true, "a file is there")
    eq(api.fs_exists(dir .. "/nothing"), false, "nothing is not")
    api.fs_copy(dir .. "/a", dir .. "/c")
    eq(api.fs_stat(dir .. "/c/b/x.txt").size, 1, "a folder is copied with what it holds")
    eq(pcall(api.fs_copy, dir .. "/a", dir .. "/c"), false, "a copy never overwrites")
    api.fs_remove(dir)
    eq(api.fs_exists(dir), false, "a folder paw made is removed with what it holds")
    local space = api.fs_space(T.scratch)
    eq(space.total >= space.free and space.free > 0, true, "the space of the disk")
    eq(api.which("sh") ~= nil and api.which("sh"):match("/sh$") ~= nil, true, "sh is on the PATH")
    eq(api.which("no-such-program-paw"), nil, "a program that is not there")
  end
)

test("paw.util.tmpname gives a new empty file in the temporary folder, and each call its own", function()
  local dir = (os.getenv("TMPDIR") or "/tmp"):gsub("/+$", "")
  local made = {}
  T.after(function()
    for _, path in ipairs(made) do
      os.remove(path)
    end
  end)
  made[#made + 1] = paw.util.tmpname()
  made[#made + 1] = paw.util.tmpname()
  local first, second = made[1], made[2]
  eq(first:sub(1, #dir + 1), dir .. "/", "the file is in the temporary folder")
  eq(first ~= second, true, "a second call gives another path")
  for _, path in ipairs(made) do
    local file = assert(io.open(path, "r"), path .. " is there")
    eq(file:read("*a"), "", path .. " is empty")
    file:close()
  end
end)

test("paw.util.copy copies tables all the way down", function()
  local a = { 1, { x = { 2 } }, name = "n" }
  local b = paw.util.copy(a)
  b[2].x[1] = 3
  eq(a[2].x[1], 2, "the copy shares no table with the original")
  eq(b.name, "n", "and has its values")
end)

test("paw.fs reads a file and a JSON file, and gives nil and a message for a missing or wrong file", function()
  local dir = T.scratch .. "/shared-fs-json"
  T.after(function() pcall(api.fs_remove, dir) end)
  local path = dir .. "/sub/state.json"
  eq(paw.fs.write_json(path, { name = "Bass", list = { 1, 2 } }), true, "write_json makes the folder")
  eq(paw.fs.read_json(path), { name = "Bass", list = { 1, 2 } }, "read_json gives the value back")
  eq(paw.fs.read(path):sub(-1), "\n", "the file ends with a new line")
  local text, why = paw.fs.read(dir .. "/nothing.txt")
  eq(text, nil, "a missing file gives nil")
  eq(why:find(dir .. "/nothing.txt", 1, true) ~= nil, true, "and a message that names it: " .. tostring(why))
  T.write_file(dir .. "/bad.json", "{ not json")
  local value, bad = paw.fs.read_json(dir .. "/bad.json")
  eq(value, nil, "text that is not JSON gives nil")
  eq(bad:find(dir .. "/bad.json", 1, true) ~= nil, true, "and a message that names the file: " .. tostring(bad))
  local ok, cannot = paw.fs.write_json(dir .. "/bad.json/inside.json", {})
  eq(ok, nil, "a file under a file gives nil")
  eq(type(cannot), "string", "and a message")
end)

test("paw.fs makes folders and writes text, and gives nil and a message where it cannot", function()
  local dir = T.scratch .. "/shared-fs-dirs"
  T.after(function() pcall(api.fs_remove, dir) end)
  eq(paw.fs.ensure_dir(dir .. "/a/b"), true, "ensure_dir makes each missing folder")
  eq(paw.fs.ensure_dir(dir .. "/a/b"), true, "and a folder that is there already is fine")
  eq(paw.fs.write_text(dir .. "/c/d/notes.txt", "one\n"), true, "write_text makes the folder of the file")
  eq(paw.fs.read(dir .. "/c/d/notes.txt"), "one\n", "and writes the text as it is")
  T.write_file(dir .. "/file", "")
  local made, why = paw.fs.ensure_dir(dir .. "/file/under")
  eq(made, nil, "a folder under a file gives nil")
  eq(why:find(dir .. "/file/under", 1, true) == 1, true, "and a message that starts with the folder: " .. tostring(why))
  local wrote, cannot = paw.fs.write_text(dir .. "/file/under/x.txt", "")
  eq(wrote, nil, "a file under a file gives nil")
  eq(cannot:find("runtime error", 1, true), nil, "and a message without the words of the kernel: " .. tostring(cannot))
end)

test("paw.api.env gives paw's own folders in the XDG folders of the run", function()
  local env = api.env()
  local rows = {
    { env.data_dir, "XDG_DATA_HOME" },
    { env.state_dir, "XDG_STATE_HOME" },
    { env.cache_dir, "XDG_CACHE_HOME" },
  }
  for _, row in ipairs(rows) do
    eq(row[1], os.getenv(row[2]) .. "/paw", "paw's folder in " .. row[2])
  end
end)

test("paw.util: dirname, basename, shell_quote, sorted_keys, sorted_ids, shallow_copy, exists and fail", function()
  local cases = {
    { "/a/b.wav", "/a", "b.wav" },
    { "b.wav", ".", "b.wav" },
    { "/b.wav", "/", "b.wav" },
  }
  for _, c in ipairs(cases) do
    eq(paw.util.dirname(c[1]), c[2], "dirname of " .. c[1])
    eq(paw.util.basename(c[1]), c[3], "basename of " .. c[1])
  end
  eq(paw.util.shell_quote("it's"), "'it'\\''s'", "a quote in the text")
  eq(paw.util.sorted_keys({ [10] = 1, [2] = 1, [1] = 1 }), { 1, 2, 10 }, "numbers by value")
  eq(paw.util.sorted_keys({ b = 1, a = 1 }), { "a", "b" }, "texts in order")
  local ids = {}
  for id = 40, 1, -3 do
    ids[id] = true
  end
  eq(
    paw.util.sorted_ids(ids),
    { 1, 4, 7, 10, 13, 16, 19, 22, 25, 28, 31, 34, 37, 40 },
    "ids in ascending order, whatever the order of the table"
  )
  eq(paw.util.sorted_ids({}), {}, "no ids")
  local inner = { 1 }
  local copy = paw.util.shallow_copy({ inner = inner, n = 2 })
  eq(copy.inner == inner and copy.n == 2, true, "a shallow copy shares the tables in it")
  eq(paw.util.shallow_copy(5), 5, "a value that is not a table is given back")
  T.fresh()
  local id = paw.add_part({ name = "Here" }).id
  eq(paw.util.exists(api.part_get, id), true, "a part that is there")
  eq(paw.util.exists(api.part_get, nil), false, "no id")
  api.part_remove(id)
  eq(paw.util.exists(api.part_get, id), false, "a part that is gone")
  T.fails(function() paw.util.fail("bar %d of %s", 3, "song") end, "^bar 3 of song$", "fail formats its text")
  T.fails(function() paw.util.fail("50% done") end, "^50%% done$", "with no values the text stays as it is")
end)

test(
  "a table marked as a JSON array is written as one when it is empty",
  function() eq(api.json_encode({ list = api.json_array(), map = {} }), '{"list":[],"map":{}}', "[] and {}") end
)

test("paw.api.device_find finds a kind of device by its kind, its format, or its name in any case", function()
  local synth = api.device_find({ kind = "synth" })
  eq(synth and synth.kind, "synth", "by kind")
  eq(api.device_find({ name = synth.name:upper() }).kind, "synth", "by name in any case")
  eq(api.device_find({ kind = "synth", format = "clap" }), nil, "not in another format")
  eq(api.device_find({ name = "no such device" }), nil, "nothing")
  local builtin = api.device_find_all({ format = "builtin" })
  eq(#builtin > 1 and builtin[1].format, "builtin", "device_find_all: a list")
end)

test(
  "paw.xml reads a DOCTYPE, comments, CDATA, references and quotes with > in them, and writes back what did not change byte for byte",
  function()
    local xml = paw.xml
    local root = assert(
      xml.decode(
        '\239\187\191<?xml version="1.0"?><!DOCTYPE x [ <!ENTITY a "b"> ]><!-- c --><a k="1 > 0" j=\'q\'>'
          .. "<b>x &amp; y &#233; &#x263A; &a;</b><![CDATA[<raw>]]><c/></a>"
      )
    )
    eq(root.name, "a", "the root")
    eq(root.attr.k .. "|" .. root.attr.j, "1 > 0|q", "attributes, a > inside quotes")
    eq(xml.text(root, "b"), "x & y é ☺ &a;", "references as UTF-8, an entity of the DTD as written")
    eq(root.text, "<raw>", "CDATA as text")
    eq(#root:all(), 2, "two child elements")
    eq(select(2, xml.decode("<a><b></a>")) ~= nil, true, "a tag closed by the wrong one is an error")
    local made = xml.element("Part", { name = 'A "b" & c', gain = 0.5, on = true }, { "name" })
    made:add("Note", { key = 60 })
    eq(
      xml.encode(made),
      '<Part name="A &quot;b&quot; &amp; c" gain="0.5" on="true"><Note key="60"/></Part>',
      "written: `order` first, then by name"
    )
    local text = '<?xml version="1.0"?>\n<r  a = "1"  >\n  <x v="&#65;"/>\n  <y v="2" ></y>\n</r>\n'
    local tree = assert(xml.decode(text, { spans = true }))
    eq(xml.encode(tree, { source = text }), text, "unchanged: the same bytes")
    tree.children[2].attr.v = "3"
    table.remove(tree.children, 1)
    eq(
      xml.encode(tree, { source = text }),
      '<?xml version="1.0"?>\n<r  a = "1"  >\n  <y v="3"></y>\n</r>\n',
      "a changed element written anew, a removed one gone with the space before it"
    )
  end
)

test("paw.toml reads TOML with its keys in order, says the line of an error, and writes a table back", function()
  local t = assert(paw.toml.decode([==[
# a comment
b = "x\ty"   # after a value
a = 1
[t.u]
c = [1, 2,
  3, ]
d = { f = true, e = 'lit' }
[[arr]]
x = 2.5
]==]))
  eq(
    paw.json.encode(t),
    '{"a":1,"arr":[{"x":2.5}],"b":"x\\ty","t":{"u":{"c":[1,2,3],"d":{"e":"lit","f":true}}}}',
    "the table"
  )
  eq(table.concat(getmetatable(t).__keys, ","), "b,a,t,arr", "keys in the order written")
  eq(select(2, paw.toml.decode("a = 1\na = 2")):match("^line 2: ") ~= nil, true, "the line of an error")
  eq(paw.toml.encode({ m2 = "11.0", out = "ks=D1" }, true), '{ m2 = "11.0", out = "ks=D1" }', "a value on one line")
  eq(paw.json.encode(paw.toml.decode(paw.toml.encode(t))), paw.json.encode(t), "a document written reads back the same")
end)
