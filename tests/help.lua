-- Tests of help (paw/help.tl and paw/markdown.tl): the Markdown made into
-- text, tags, `:help` and its completion, following links and coming back,
-- `K`, `:helpgrep`, pages of extensions that are not loaded, and help in a
-- window of the graphical frontend. Loaded by tests/suite.lua with its helpers.
local T = ...
local test, eq = T.test, T.eq
local api = paw.api
local L = paw.layout
local H = paw.help
local md = paw.markdown

local initial = L.capture()

local function clean()
  paw.keymap.feed("<Esc><Esc>")
  while paw.ui.float do
    paw.ui.close()
  end
  for _, buf in ipairs(L.buffers_list()) do
    if buf.type == "textbuf" then L.buf_delete(buf) end
  end
  L.restore(initial)
  paw.ui.focus("arrange")
end

local function start() return T.start({ reset = clean }) end

--- The help window the keyboard is in: its buffer's name, the line under
--- its cursor and the cursor.
local function here()
  local win, buf, t, s = paw.textbuf.here()
  if not win then return nil end
  return buf.name, t:line(s.row), s
end

--- Put the cursor on the first line that holds `text`, on its first character.
local function cursor_on(text)
  local _, _, t, s = paw.textbuf.here()
  for row = 1, t:count() do
    local at = t:line(row):find(text, 1, true)
    if at then
      s.row, s.col = row, md.width(t:line(row):sub(1, at - 1))
      return row
    end
  end
  error("no line holds " .. text, 2)
end

-- Markdown --------------------------------------------------------------------------

test("Markdown is made into text: headings with their tag, bullets, aligned tables, code apart, links", function()
  local doc = md.render(
    md.parse(table.concat({
      "# Title",
      "",
      "## A section",
      "",
      "Some **bold** and *italic* words with `gU` and a [link](other.md#there).",
      "",
      "- one item that is long enough to wrap onto the next line of the page, so that the hanging indent shows",
      "  - a nested item",
      "1. first",
      "",
      "| Key | What |",
      "| --- | --- |",
      "| `dd` | delete a part |",
      "| `yy` | yank it |",
      "",
      "```lua",
      'paw.opt.keys = "classic"',
      "```",
    }, "\n")),
    { width = 60, heading_tag = function(b) return b.level == 1 and "title" or "a-section" end }
  )
  local text = {}
  for i, line in ipairs(doc.lines) do
    text[i] = line.text
  end
  local shown = table.concat(text, "\n")
  eq(text[1]:match("^Title %s+%*title%*$") ~= nil, true, "the title with its tag at the right: " .. text[1])
  eq(md.width(text[1]), 60, "the tag ends at the page's edge")
  eq(text[3], string.rep("─", 60), "a rule above a section")
  eq(shown:find("Some bold and italic words with gU and a link.", 1, true) ~= nil, true, "marks taken out: " .. shown)
  eq(shown:find("  • one item that is long enough", 1, true) ~= nil, true, "a bullet")
  eq(
    shown:find("\n    so that the hanging indent shows", 1, true) ~= nil or shown:find("\n    [^ ]", 1) ~= nil,
    true,
    "the item goes on under its text"
  )
  eq(shown:find("      • a nested item", 1, true) ~= nil, true, "a nested item deeper")
  eq(shown:find("\n 1. first", 1, true) ~= nil, true, "a number")
  eq(
    shown:find(
      "Key  What\n───  ─────────────\ndd   delete a part\nyy   yank it",
      1,
      true
    ) ~= nil,
    true,
    "the table's columns aligned: " .. shown
  )
  eq(shown:find('\n    paw.opt.keys = "classic"', 1, true) ~= nil, true, "code indented")
  -- What each piece is drawn as, and the link's target.
  local para
  for _, line in ipairs(doc.lines) do
    if line.text:find("^Some") then para = line end
  end
  local styles = {}
  for _, span in ipairs(para.spans) do
    styles[#styles + 1] = span[3]
  end
  eq(table.concat(styles, " "), "HelpBold HelpItalic HelpCode HelpLink", "bold, italic, code, link")
  eq(para.links[1][3], "other.md#there", "the link's target")
  eq(para.codes[1][3], "gU", "the code, for tags")
end)

test("a table too wide for the page wraps its widest column", function()
  local long = string.rep("word ", 30)
  local doc = md.render(md.parse("| A | B |\n| --- | --- |\n| `x` | " .. long .. " |\n| `y` | short |"), { width = 40 })
  for _, line in ipairs(doc.lines) do
    eq(md.width(line.text) <= 40, true, "within the page: " .. line.text)
  end
  eq(doc.lines[3].text:match("^x  word") ~= nil, true, "the first column keeps its width")
  eq(doc.lines[4].text:match("^   word") ~= nil, true, "the cell goes on under itself")
end)

-- Tags -------------------------------------------------------------------------------

test("tags are found for keys, commands, options, Lua modules, sections and pages", function()
  start()
  local function where(topic)
    local tag = H.lookup(topic)
    return tag and tag.source.name .. " " .. tag.name or "none"
  end
  eq(where("gL"), "keys.md gL", "a key: its row in the key table")
  eq(where(":s"), "ex.md :s", "a command")
  eq(where("'timebind'"), "options.md 'timebind'", "an option")
  eq(where("paw.qf"), "lua-addresses.md paw.qf", "a Lua module")
  eq(where("key-rule"), "key-rule.md key-rule", "a section named in the page")
  eq(where("quickfix-list"), "quickfix.md quickfix-list", "a heading")
  eq(where("terminal"), "grammar.md terminal", "an old page's name, kept as a tag")
  eq(where("grammar"), "grammar.md grammar", "a page")
  eq(where("course-5"), "course/05-grammar.md course-5", "a lesson")
  eq(where("notation"), "notation/README.md notation", "an extension")
  eq(where("notation-keys"), "notation/doc/reference.md notation-keys", "an extension's heading, on a page of its doc/")
  eq(where("notation-popovers"), "notation/doc/reference.md notation-popovers", "another")
  eq(where("ic"), "keys.md ic", "a text object: its row in the key table")
  eq(where("<C-w>o"), where("Ctrl-w o"), "a key written either way")
  -- Each lands on the line that names it.
  local tag = H.lookup("gU")
  eq(H.page(tag.source).lines[(H.place(tag))].text:find("gU", 1, true) ~= nil, true, "the tag's line names it")
end)

test(
  "the manual's pages are found by kind: their folder's, else the section of docs/README.md that lists them",
  function()
    start()
    local docs = T.scratch .. "/helpkinds/docs"
    for _, dir in ipairs({ "tutorials/course", "how-to", "reference", "explanation" }) do
      os.execute("mkdir -p '" .. docs .. "/" .. dir .. "'")
    end
    T.write_file(
      docs .. "/README.md",
      table.concat({
        "# Manual",
        "",
        "## Tutorials",
        "",
        "- [Course](tutorials/course/README.md)",
        "",
        "## Reference",
        "",
        "- [Zeta](reference/zeta.md)",
        "- [Old](old.md)",
        "- [Alpha](reference/alpha.md)",
        "",
        "## Explanation",
        "",
        "- [Why](why.md)",
      }, "\n")
    )
    local files = {
      "tutorials/course/README.md",
      "tutorials/course/02-two.md",
      "tutorials/course/01-one.md",
      "how-to/record.md",
      "reference/record.md",
      "reference/alpha.md",
      "reference/zeta.md",
      "reference/keys.md",
      "explanation/about-x.md",
      "old.md",
      "why.md",
      "loose.md",
    }
    for _, rel in ipairs(files) do
      T.write_file(docs .. "/" .. rel, "# " .. rel .. "\n")
    end
    local got = {}
    for _, s in ipairs(H.manual_sources(H.normalize(docs))) do
      got[#got + 1] = s.group .. ":" .. s.name .. "=" .. s.aliases[1]
    end
    eq(
      table.concat(got, " "),
      table.concat({
        -- Reference first, as docs/README.md orders it, then the rest by name.
        "reference:zeta.md=zeta",
        "reference:old.md=old",
        "reference:alpha.md=alpha",
        "reference:keys.md=keys",
        "reference:loose.md=loose",
        "reference:reference/record.md=reference-record",
        "how-to:how-to/record.md=how-to-record",
        "explanation:why.md=why",
        "explanation:about-x.md=about-x",
        "tutorials:course/README.md=course",
        "tutorials:course/01-one.md=course-1",
        "tutorials:course/02-two.md=course-2",
      }, " "),
      "kinds, names and order"
    )
    -- The contents show them under the four headings, in Diátaxis' order.
    local text = {}
    for _, line in ipairs(H.page(H.index().sources[1]).lines) do
      text[#text + 1] = line.text
    end
    text = table.concat(text, "\n")
    local at = {}
    for _, heading in ipairs({ "Tutorials", "How-to guides", "Reference", "Explanation", "Extensions" }) do
      at[#at + 1] = text:find("\n" .. heading .. " ", 1, true) or text:find("\n" .. heading .. "\n", 1, true) or 0
    end
    eq(
      at[1] > 0 and at[1] < at[2] and at[2] < at[3] and at[3] < at[4] and at[4] < at[5],
      true,
      "the kinds in order: " .. table.concat(at, " ")
    )
  end
)

test("a link to the manual's contents page goes to help's contents", function()
  start()
  local index = H.index()
  local readme = index.sources[1].readme
  eq(readme ~= nil and readme:match("/docs/README%.md$") ~= nil, true, "the contents stand for docs/README.md")
  eq(index.by_path[readme], index.sources[1], "found by its path")
end)

test("a topic finds the tag itself first, then those that start with it, then those that hold its letters", function()
  start()
  local found = H.find("key-r", 3)
  eq(found[1].name, "key-rule", "the start of a tag")
  found = H.find("qflst", 5)
  eq(found[1] ~= nil and found[1].name:find("q") ~= nil, true, "letters in order")
  eq(H.find("gU", 1)[1].name, "gU", "the tag itself")
  local completion = paw.commands.complete("help key-r")
  eq(completion[1] and completion[1].text, "help key-rule", "Tab completes the tag")
  completion = paw.commands.complete("help quickfx")
  local any = false
  for _, c in ipairs(completion) do
    any = any or c.label == "quickfix-list"
  end
  eq(any, true, "a fuzzy match is offered too")
end)

-- The help window -------------------------------------------------------------------

test(":help opens the contents in a window split off, which cannot be changed", function()
  start()
  local before = #L.windows()
  paw.cmd("help")
  local name, line = here()
  eq(name, "help://index", "the contents")
  eq(#L.windows(), before + 1, "in a window of its own")
  eq(line:find("paw help", 1, true) ~= nil, true, "at the top")
  local count = paw.textbuf.buf().state.text:count()
  paw.keymap.feed("dd")
  paw.keymap.feed("x")
  eq(paw.textbuf.buf().state.text:count(), count, "dd removed nothing")
  eq(T.message():find("cannot be changed", 1, true) ~= nil, true, "and says why: " .. T.message())
  paw.keymap.feed("i")
  eq(paw.keymap.mode, "n", "no insert mode")
  -- Text in it can be chosen and yanked as any text.
  paw.keymap.feed("ggVy")
  eq(paw.keymap.getreg('"').kind, "lines", "yanked")
  -- A second :help reuses the window.
  paw.cmd("help", { "gU" })
  eq(#L.windows(), before + 1, "the same window")
  local _, at = here()
  eq(at:find("gU", 1, true) ~= nil, true, "on the key: " .. at)
end)

--- Count the pages that help makes into lines and the files that it reads,
--- from now until the test ends.
local function count_work()
  local work = { rendered = 0, reads = {} }
  local render, read = md.render, paw.fs.read
  md.render = function(...)
    work.rendered = work.rendered + 1
    return render(...)
  end
  paw.fs.read = function(path, ...)
    work.reads[#work.reads + 1] = path
    return read(path, ...)
  end
  T.after(function()
    md.render, paw.fs.read = render, read
  end)
  return work
end

--- The hashes of the pages that the build of paw scanned
--- (runtime/help-index.json, which tests/tools/env.sh makes).
local function shipped_hashes()
  local file = assert(paw.fs.read_json("runtime/help-index.json"))
  return file.pages
end

test("the first look at help takes the outlines of the build and scans no page that paw ships", function()
  start()
  H.forget()
  local work = count_work()
  local index = H.index()
  local shipped, paths = shipped_hashes(), {}
  for _, source in ipairs(index.sources) do
    paths[#paths + 1] = source.path
  end
  local hashes = api.files_hash(paths)
  local scanned, from_build = {}, 0
  for _, name in ipairs(H.scanned) do
    scanned[name] = true
  end
  for _, source in ipairs(index.sources) do
    if source.path and shipped[hashes[source.path] or ""] then
      from_build = from_build + 1
      eq(scanned[source.name], nil, source.name .. " is shipped and not scanned")
    end
  end
  eq(from_build > 100, true, "the pages from the build: " .. from_build)
  eq(#H.scanned < 10, true, "the pages scanned: " .. table.concat(H.scanned, " "))
  eq(work.rendered, 0, "no page made into lines")
end)

test(
  "help scans each page again when the file of the build is of another reader, width or form, or not JSON",
  function()
    start()
    local root = T.scratch .. "/build"
    os.execute("mkdir -p '" .. root .. "/docs/reference' '" .. root .. "/runtime'")
    T.write_file(root .. "/docs/README.md", "# Manual\n")
    T.write_file(root .. "/docs/reference/one.md", "# One\n\n## First part\n\n- `zq` a key\n")
    T.write_file(root .. "/docs/reference/two.md", "# Two\n\n## Second part\n")
    local roots = H.roots
    H.roots = function() return { root } end
    T.after(function()
      H.roots = roots
      H.forget()
    end)
    local file = root .. "/runtime/help-index.json"
    H.write_shipped(file, root)
    local real = paw.fs.read(file)
    local one
    for hash, page in pairs(api.json_decode(real).pages) do
      if page.path == "docs/reference/one.md" then one = hash end
    end
    local function changed(change)
      local data = api.json_decode(real)
      change(data)
      return api.json_encode(data)
    end
    local rows = {
      { what = "the same file", text = real, scanned = "" },
      { what = "another reader", text = changed(function(f) f.reader = "other" end), scanned = "one.md two.md" },
      { what = "another width", text = changed(function(f) f.width = f.width - 1 end), scanned = "one.md two.md" },
      { what = "another form", text = changed(function(f) f.form = f.form + 1 end), scanned = "one.md two.md" },
      { what = "not JSON", text = "{ not json", scanned = "one.md two.md" },
      {
        what = "a page of the wrong shape",
        text = changed(function(f) f.pages[one].headings = { { level = 1 } } end),
        scanned = "one.md",
      },
    }
    for _, row in ipairs(rows) do
      T.write_file(file, row.text)
      H.forget()
      H.index()
      local pages = {}
      for _, name in ipairs(H.scanned) do
        if name:match("^%a+%.md$") and name ~= "formats.md" then pages[#pages + 1] = name end
      end
      table.sort(pages)
      eq(table.concat(pages, " "), row.scanned, row.what .. ": the pages scanned")
    end
  end
)

test("help scans the page of an extension that paw does not ship, or that changed after the build", function()
  start()
  local bundled
  for _, source in ipairs(H.index().sources) do
    if source.ext and not paw.ext.loaded[source.ext] and source.name == source.ext .. "/README.md" then
      bundled = bundled or source
    end
  end
  local text = paw.fs.read(bundled.path)
  local extensions = api.env().config_dir .. "/extensions/"
  local rows = {
    { what = "a copy of a shipped page", ext = bundled.ext, text = text, scanned = false, topic = bundled.ext },
    {
      what = "a shipped page changed",
      ext = bundled.ext,
      text = text .. "\n## Lately added\n\nNew words.\n",
      scanned = true,
      topic = bundled.ext .. "-lately-added",
    },
    {
      what = "a page that paw does not ship",
      ext = "helpmine",
      text = "# helpmine\n\n## Its keys\n\nNone yet.\n",
      scanned = true,
      topic = "helpmine-its-keys",
    },
  }
  for _, row in ipairs(rows) do
    local dir = extensions .. row.ext
    os.execute("mkdir -p '" .. dir .. "'")
    T.write_file(dir .. "/README.md", row.text)
    T.after(function()
      os.remove(dir .. "/README.md")
      os.remove(dir)
      H.forget()
    end)
    H.forget()
    T.keys(":help " .. row.topic .. "<CR>")
    eq((here()), "help://" .. row.ext .. "/README.md", row.what .. ": the page of " .. row.topic)
    local scanned = false
    for _, name in ipairs(H.scanned) do
      scanned = scanned or name == row.ext .. "/README.md"
    end
    eq(scanned, row.scanned, row.what .. ": scanned")
    os.remove(dir .. "/README.md")
    os.remove(dir)
  end
end)

test(":help reads and makes into lines only the page it shows", function()
  start()
  local page = H.lookup("gU").source
  local work = count_work()
  T.keys(":help gU<CR>")
  eq((here() or ""), "help://" .. page.name, "it opens the page")
  eq(work.rendered, 1, "one page made into lines")
  eq(table.concat(work.reads, " "), page.path, "one file read")
end)

test("the tags of the scan are the tags of each page made into lines, on the manual and each README", function()
  start()
  local index = H.index()
  local want = {}
  local function put(name, source, row, col, prio)
    if not name or name == "" or (want[name] and want[name].prio <= prio) then return end
    want[name] = { at = source.name .. ":" .. row .. ":" .. col, prio = prio }
  end
  local mismatches, count = {}, 0
  local by_source = {}
  for _, tag in pairs(index.tags) do
    by_source[tag.source] = by_source[tag.source] or {}
    table.insert(by_source[tag.source], tag)
  end
  local got = {}
  for _, source in ipairs(index.sources) do
    local doc = H.page(source)
    for _, alias in ipairs(source.aliases) do
      put(alias, source, 1, 0, 0)
    end
    for _, a in ipairs(doc.anchors) do
      if a.line then
        H.tags_of_anchor(source, a, function(name, prio) put(name, source, a.row, a.col or 0, prio) end)
      end
    end
    for _, tag in ipairs(by_source[source] or {}) do
      local row, col = H.place(tag)
      got[tag.name] = source.name .. ":" .. row .. ":" .. col
    end
  end
  for name, w in pairs(want) do
    count = count + 1
    if got[name] ~= w.at then mismatches[#mismatches + 1] = name .. " " .. w.at .. " ~= " .. tostring(got[name]) end
  end
  for name, at in pairs(got) do
    if not want[name] then mismatches[#mismatches + 1] = name .. " only in the scan, at " .. at end
  end
  table.sort(mismatches)
  eq(count > 5000, true, "the tags of the manual: " .. count)
  eq(table.concat(mismatches, "\n", 1, math.min(#mismatches, 20)), "", #mismatches .. " tags differ")
end)

test("the index keeps a few hundred bytes for each tag", function()
  start()
  H.forget()
  collectgarbage("collect")
  collectgarbage("collect")
  local before = collectgarbage("count")
  local tags = #H.index().list
  collectgarbage("collect")
  collectgarbage("collect")
  local per_tag = (collectgarbage("count") - before) * 1024 / tags
  eq(per_tag < 768, true, string.format("%d bytes for each of %d tags", per_tag, tags))
end)

test(":help with a topic puts the cursor on its line, and says when there is none", function()
  start()
  paw.cmd("help", { "key-rule" })
  local name, line = here()
  eq(name, "help://key-rule.md", "the page")
  eq(line:find("The key rule", 1, true) ~= nil, true, "the heading: " .. line)
  paw.cmd("help", { "zzzzqqqqxxxx" })
  eq(T.message():find("no help for zzzzqqqqxxxx", 1, true) ~= nil, true, T.message())
  T.after(function() paw.commands.specs:remove("test.nopage") end)
  paw.command("test.nopage", function() end, { args = "[count] [by=N]", desc = "Move the thing" })
  T.keys(":help test.nopage<CR>")
  eq(
    T.message(),
    ":test.nopage [count] [by=N]  Move the thing",
    "a command with no page: its arguments and its description"
  )
end)

test("Ctrl-] follows a link, Ctrl-t and Ctrl-o come back", function()
  start()
  paw.cmd("help")
  local row = cursor_on("Motions, operators and modes")
  paw.keymap.feed("<C-]>")
  local name = here()
  eq(name, "help://grammar.md", "followed")
  paw.keymap.feed("<C-t>")
  local back, _, s = here()
  eq(back, "help://index", "Ctrl-t comes back")
  eq(s.row, row, "to the line")
  paw.keymap.feed("<C-]>")
  eq((here()), "help://grammar.md", "followed again")
  paw.keymap.feed("<C-o>")
  eq((here()), "help://index", "Ctrl-o comes back too")
  -- On code, Ctrl-] goes to its tag; Enter does what Ctrl-] does.
  paw.cmd("help", { "windows-buffers-and-tabs" })
  cursor_on(":only")
  paw.keymap.feed("<CR>")
  local _, line = here()
  eq(line:find(":only", 1, true) ~= nil, true, "Enter followed the code: " .. line)
end)

test("K looks up the word under the cursor", function()
  start()
  paw.cmd("help", { "ex" })
  cursor_on("quickfix")
  paw.keymap.feed("K")
  local name, line = here()
  eq(name ~= nil, true, "a page")
  eq(line:lower():find("quickfix", 1, true) ~= nil, true, "where quickfix is: " .. line)
end)

test(":helpgrep puts every line that holds the words in the quickfix list and goes to the first", function()
  start()
  T.keys(":helpgrep timebind<CR>")
  local list = paw.qf.current()
  eq(list.title, "helpgrep timebind", "the list")
  eq(#list.entries > 1, true, "with entries")
  for _, e in ipairs(list.entries) do
    eq(e.text:lower():find("timebind", 1, true) ~= nil, true, "each holds it")
  end
  eq(
    paw.qf.where(list.entries[1]):match("^.+:%d+$") ~= nil,
    true,
    "named by page and line: " .. paw.qf.where(list.entries[1])
  )
  local _, line = here()
  eq(line and line:lower():find("timebind", 1, true) ~= nil, true, "the cursor on the first")
  paw.cmd("cnext")
  local _, second = here()
  eq(second:lower():find("timebind", 1, true) ~= nil, true, "]q goes on to the next")
end)

test(":helpgrep makes no page into lines until a result opens", function()
  start()
  H.index()
  local work = count_work()
  T.keys(":helpgrep timebind<CR>")
  local entries = paw.qf.current().entries
  local pages = {}
  for _, e in ipairs(entries) do
    pages[e.location.uri] = true
  end
  eq(next(pages, next(pages)) ~= nil, true, "results in more than one page")
  eq(work.rendered, 1, "only the page of the first result, which it opens")
  eq((here()), "help://" .. entries[1].location.uri:match("^paw://help/(.+)$"), "the first result is open")
end)

--- True when the first word of `words` starts at the column `col` of
--- `line`, case aside.
local function starts_at(line, col, words)
  local word, from = words:match("^(%S+)"):lower(), 1
  while true do
    local at = line:lower():find(word, from, true)
    if not at then return false end
    if md.width(line:sub(1, at - 1)) == col then return true end
    from = at + 1
  end
end

test("a :helpgrep result opens its page on the row and column of the words", function()
  start()
  local dir = T.scratch .. "/helpgrepdemo"
  os.execute("mkdir -p '" .. dir .. "'")
  T.write_file(
    dir .. "/demo.md",
    table.concat({
      "# Grep demo",
      "",
      "A zebrafish starts this paragraph, which goes on and on with more words",
      "so that it fills the row, and then the word zebrafish comes again on",
      "its second line.",
      "",
      "| Key | What |",
      "| --- | --- |",
      "| `zq` | the `zebrafish` key |",
      "",
      "- an item with **zebrafish** in bold",
      "",
      "See [the quagga page](quagga-target.md) for an \\_escaped\\_ star.",
      "",
      "An _okapi_ walks on, and a line of words goes on so that the page wraps the gnu",
      "antelope at the end.",
      "",
      "<!-- a comment",
      "with a narwhal in it -->",
      "",
    }, "\n")
  )
  H.add(dir .. "/demo.md", { tag = "helpgrepdemo" })
  T.after(function()
    table.remove(H.extra)
    H.dirty = true
  end)
  local rows = {
    { what = "a word on many lines", words = "zebrafish", lines = { 3, 4, 9, 11 } },
    { what = "the text of a link", words = "quagga page", lines = { 13 } },
    { what = "the target of a link", words = "quagga-target", lines = {} },
    { what = "an escaped character", words = "an _escaped_ star", lines = { 13 } },
    { what = "across italic marks", words = "okapi walks", lines = { 15 } },
    { what = "across a line of the source and a row of the page", words = "the gnu antelope", lines = { 15 } },
    { what = "a comment of many lines", words = "narwhal", lines = {} },
  }
  for _, row in ipairs(rows) do
    paw.qf.set({}, { title = "none" })
    T.keys(":helpgrep " .. row.words .. "<CR>")
    local entries = paw.qf.current().entries
    local got, at = {}, {}
    for i = 1, #entries do
      local name, line, cursor = here()
      got[i] = tonumber(paw.qf.where(entries[i]):match(":(%d+)$"))
      at[#at + 1] = name == "help://helpgrepdemo.md" and starts_at(line, cursor.col, row.words) and cursor.row
      T.keys("]q")
    end
    eq(got, row.lines, row.what .. ": the lines of the source")
    local distinct = {}
    for i, place in ipairs(at) do
      eq(place ~= false, true, row.what .. ": result " .. i .. " opens at the words")
      distinct[place] = true
    end
    local count = 0
    for _ in pairs(distinct) do
      count = count + 1
    end
    eq(count, #row.lines, row.what .. ": a row for each result")
    if #row.lines == 0 then
      eq(T.message():find("no help holds", 1, true) ~= nil, true, row.what .. ": " .. T.message())
    end
    T.keys("<Esc>")
  end
  T.keys(":helpgrep zebrafish<CR>")
  eq(paw.qf.current().entries[3].text, "zq  the zebrafish key", "a row of a table as the list shows it")
end)

test("the page of an extension that is not loaded says how to load it", function()
  start()
  local dir = T.scratch .. "/helpdemo"
  os.execute("mkdir -p '" .. dir .. "'")
  T.write_file(dir .. "/README.md", "# helpdemo\n\nAn extension for the help tests.\n\n## Popovers\n\nThey pop.\n")
  H.add(dir .. "/README.md", { tag = "helpdemo", ext = "helpdemo", dir = dir })
  paw.cmd("help", { "helpdemo-popovers" })
  local name = here()
  eq(name, "help://helpdemo.md", "its page")
  eq(T.message():find("helpdemo is not loaded", 1, true) ~= nil, true, "said: " .. T.message())
  local text =
    table.concat(paw.textbuf.buf().state.text.lines[3] and { paw.textbuf.buf().state.text.lines[3].text } or {}, "")
  local all = {}
  for _, l in ipairs(paw.textbuf.buf().state.text.lines) do
    all[#all + 1] = l.text
  end
  all = table.concat(all, " ")
  eq(all:find("This extension is not loaded", 1, true) ~= nil, true, "the page says so: " .. text)
  eq(all:find('paw.ext.load("' .. H.normalize(dir) .. '")', 1, true) ~= nil, true, "and how to load it")
  table.remove(H.extra)
  H.dirty = true
  -- A bundled one is loaded by its name.
  local name
  for _, ext in ipairs(paw.ext.bundled()) do
    if not paw.ext.loaded[ext] and io.open("extensions/" .. ext .. "/README.md") then name = name or ext end
  end
  if name then
    paw.cmd("help", { name })
    local text = {}
    for _, l in ipairs(paw.textbuf.buf().state.text.lines) do
      text[#text + 1] = l.text
    end
    eq(table.concat(text, "\n"):find(":ext.load " .. name, 1, true) ~= nil, true, name .. "'s page names :ext.load")
  end
end)

test("Ctrl-] in the keys picker opens the help of the key chosen", function()
  start()
  paw.pick("keys", { query = "<C-w>o" })
  paw.keymap.feed("<C-]>")
  local name, line = here()
  eq(name, "help://keys.md", "the key table: " .. T.message())
  eq(line:find("<C-w>o", 1, true) ~= nil, true, "at the key: " .. tostring(line))
  -- And in the commands picker, the command's.
  paw.pick("commands", { query = "helpgrep" })
  paw.keymap.feed("<C-]>")
  local _, at = here()
  eq(at:find(":helpgrep", 1, true) ~= nil, true, "at the command: " .. tostring(at))
end)

test("the help of a command with no tag opens where a code over a line break names it", function()
  start()
  local dir = T.scratch .. "/helpmention"
  os.execute("mkdir -p '" .. dir .. "'")
  T.write_file(dir .. "/notes.md", "# Notes\n\nSome words first.\n\nThen run `zz9cmd\nfast` once.\n")
  H.add(dir .. "/notes.md", { tag = "helpmention" })
  T.after(function()
    table.remove(H.extra)
    H.dirty = true
  end)
  H.for_command("zz9cmd")
  local name, line = here()
  eq(name, "help://helpmention.md", "the page")
  eq(line:find("zz9cmd fast", 1, true) ~= nil, true, "at the code: " .. tostring(line))
end)

test("help tags sent from the picker to the quickfix list make at most one page into lines for each page", function()
  start()
  paw.pick("help", { query = "quickfix" })
  T.settle()
  local work = count_work()
  T.keys("<C-q>")
  local pages = {}
  local entries = paw.qf.current().entries
  for _, e in ipairs(entries) do
    pages[e.location.uri:match("^paw://help/([^#]+)")] = true
  end
  local count = 0
  for _ in pairs(pages) do
    count = count + 1
  end
  eq(#entries > count, true, "more tags than pages: " .. #entries .. " tags, " .. count .. " pages")
  eq(work.rendered <= count, true, work.rendered .. " pages made into lines for " .. count .. " pages")
end)

test("the help picker previews the page from the line of the tag chosen", function()
  start()
  paw.pick("help", { query = "quickfix-list" })
  T.settle()
  local first
  for _, row in ipairs(api.ui_snapshot(200, 40)) do
    first = first or (row:find("▶ quickfix-list", 1, true) and row)
  end
  eq(
    first and first:find("│ As in Neovim, the quickfix", 1, true) ~= nil,
    true,
    "the preview from the tag: " .. tostring(first)
  )
end)

test("Enter in the help picker opens the page at the line of the tag chosen", function()
  start()
  paw.pick("help", { query = "quickfix-list" })
  T.keys("<CR>")
  local name, line = here()
  eq(name, "help://quickfix.md", "the page")
  eq(line:find("As in Neovim, the quickfix", 1, true) ~= nil, true, "at the tag: " .. tostring(line))
end)

test("the keys picker shows the help of the key chosen, wide columns, and a key line", function()
  start()
  paw.pick("keys", { query = "<C-w>o" })
  local text = table.concat(api.ui_snapshot(200, 40), "\n")
  eq(text:find("<C-w>o", 1, true) ~= nil, true, "the key is listed")
  -- A key's help is its row in the key table, so the preview names that page.
  eq(text:find("Keys, by idea", 1, true) ~= nil, true, "the manual's page is named in the preview")
  local shown = {}
  for _, e in ipairs(paw.ui.keybar.entries()) do
    shown[#shown + 1] = e[1] .. " " .. e[2]
  end
  eq(table.concat(shown, " · "), "<CR> run · <C-]> help · <Esc> close", "the key line")
  paw.ui.close()
end)

test("the key line names the view's topic of help, and every such topic is a tag", function()
  start()
  eq(H.topic_of("arrange"), "arrange-view", "the arrange view's")
  for view, topic in pairs(H.view_topics) do
    eq(H.index().tags[topic] ~= nil, true, view .. "'s topic " .. topic .. " is a tag")
  end
  paw.ui.message = nil
  local W = 200
  local bottom = api.ui_snapshot(W, 40)[40]
  eq(bottom:find(":help arrange-view", 1, true) ~= nil, true, "on the bottom line: " .. bottom)
end)

test("in the graphical frontend help opens as a docked pane, and pops out on request", function()
  start()
  local listeners = paw.remote.listeners
  paw.remote.listeners = function() return { { client = 9, watching = true } } end
  local ok, err = pcall(paw.cmd, "help", { "gU" })
  paw.remote.listeners = listeners
  assert(ok, err)
  eq(paw.canvas.open_views.textbuf, nil, "no window of its own")
  eq(paw.ui.focused, "textbuf", "the pane has the keyboard")
  local name, line = here()
  eq(name:match("^help://") ~= nil, true, "a help pane in the layout")
  eq(line:find("gU", 1, true) ~= nil, true, "at the key")
  T.keys("<C-w>f")
  eq(paw.canvas.open_views.textbuf ~= nil, true, "Ctrl-w f pops it out to a window of its own")
  paw.canvas.close("textbuf")
end)

test("the ? list puts the view's own keys first, folds aliases and has no repeats", function()
  T.start()
  paw.keymap.feed("?")
  local lines = paw.pick.state().matches
  eq(lines[1]:find("arrange", 1, true) ~= nil, true, "the view's own keys come first: " .. lines[1])
  local seen, first_global = {}, nil
  for i, line in ipairs(lines) do
    eq(seen[line], nil, "repeated: " .. line)
    seen[line] = true
    if not first_global and line:find("global%s*$") then first_global = i end
  end
  for i = first_global, #lines do
    eq(lines[i]:find("arrange%s*%a*%s*$"), nil, "a view key after global ones: " .. lines[i])
  end
  local text = table.concat(lines, "\n")
  eq(text:find("<C-z>, u", 1, true) ~= nil, true, "aliases are on one line")
  paw.keymap.feed("<Esc>")
end)

--- The items of the picker source `source` that `query` keeps, best first.
local function ranked(source, query)
  local src = paw.pick.sources:get(source)
  src = type(src) == "function" and src() or src
  local out = {}
  for _, r in ipairs(paw.pick.filter(query, src.items(), src.format, src.primary)) do
    out[#out + 1] = r
  end
  return out
end

test("`?` in the mixer finds the arrange view's `,s` for `send`, and says it is an arrange key", function()
  T.start({ reset = T.restore_layout })
  paw.ui.show("mixer")
  paw.ui.focus("mixer")
  local list = ranked("keys", "send")
  local found
  for _, r in ipairs(list) do
    if r.item.other == "arrange" and r.item.map.lhs == "<leader>ts" then found = r end
  end
  eq(found ~= nil, true, "`,s` is listed")
  eq(found.text:find("arrange view", 1, true) ~= nil, true, "as a key of the arrange view")
  eq(list[1].item.map.lhs:find("<C%-w>") == nil, true, "and the window keys do not come first")
end)

test("`,,` puts the command named like the query first", function()
  T.start({ reset = T.restore_layout })
  eq(ranked("commands", "arrange")[1].item.name, "arrange", "`:arrange` is first for arrange")
  eq(ranked("commands", "send")[1].item.name, "send", "and `:send` for send")
  eq(ranked("commands", "mixer")[1].item.name, "mixer", "and `:mixer` for mixer")
end)

test("? and Space fk search the whole description of a key, not the part that 80 columns show", function()
  T.start({ read_errors = true })
  local size = api.ui_size
  api.ui_size = function() return 80, 24 end
  T.after(function()
    api.ui_size = size
    while paw.ui.float do
      paw.ui.close()
    end
  end)
  for _, lhs in ipairs({ "?", "<Space>fk" }) do
    paw.keymap.feed(lhs)
    local shown = paw.pick.state().matches
    local cut
    for _, line in ipairs(shown) do
      if line:match("^gm ") then cut = line end
    end
    eq(
      cut ~= nil and cut:find("metronome", 1, true) == nil,
      true,
      lhs .. ": the line of gm is cut before the word: " .. tostring(cut)
    )
    paw.keymap.feed("metronome")
    local found = false
    for _, line in ipairs(paw.pick.state().matches) do
      if line:match("^gm ") then found = true end
    end
    eq(found, true, lhs .. ": metronome finds gm")
    paw.keymap.feed("<Esc>")
  end
end)
