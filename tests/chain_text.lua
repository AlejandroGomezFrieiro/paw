local T = ...
local test, eq = T.test, T.eq
local api = paw.api

--- A part with a compressor and a gain, and the handle of its chain; the
--- undo history starts after them.
local function part()
  T.start()
  local t = paw.add_part({ name = "Bus" })
  local comp = t:add_device("compressor").id
  local gain = t:add_device("gain").id
  api.undo_checkpoint()
  return t, comp, gain, { part = t.id }
end

local function codes(found)
  local out = {}
  for _, d in ipairs(found) do
    out[#out + 1] = d.line .. ":" .. d.code
  end
  return table.concat(out, " ")
end

test("the lints find a value at its default, and an allow comment turns one off", function()
  T.fresh()
  local text = "chain 1\ncompressor ratio=2\ngain\n"
  eq(codes(paw.chain.lint.run(text)), "2:L004", "ratio=2 is the default of a compressor")
  local fix = paw.chain.lint.run(text)[1].fix
  eq(fix.title ~= nil, true, "the lint has a fix")
  eq(codes(paw.chain.lint.run("chain 1\ncompressor ratio=2  -- allow L004\ngain\n")), "", "allowed on its line")
  eq(codes(paw.chain.lint.run("chain 1\ncompressor ratio=x\n")), "2:E203", "an error, and no lint after it")
end)

test("a lint of an extension finds its nodes, and its code can be allowed", function()
  T.fresh()
  local saved = paw.chain.lint.lints:save()
  T.after(function() paw.chain.lint.lints:restore(saved) end)
  paw.chain.lint.add("X001", function(linted)
    local found = {}
    for at, node in ipairs(linted.nodes) do
      if node.kind == "gain" then found[#found + 1] = { node = at, message = "a gain here" } end
    end
    return found
  end)
  eq(codes(paw.chain.lint.run("chain 1\ncompressor ratio=3\ngain\n")), "3:X001", "the gain on line 3")
  eq(codes(paw.chain.lint.run("chain 1\ncompressor ratio=3\ngain  -- allow X001\n")), "", "allowed")
  T.fails(function()
    paw.chain.lint.add("L011", function() return {} end)
  end, "belongs to the chain language", "a code of the language")
end)

test("the text of a chain names each device with its id, and applies back with no change", function()
  local _, comp, gain, h = part()
  local text = paw.chain.text(h)
  local rev = text:match('^chain 1 "Bus" rev=("?%x+"?)\n')
  T.eq(rev ~= nil, true, "a header with the part's name and a rev: " .. text)
  T.eq(
    rev:match('^"') ~= nil,
    rev:match('^"?%d') ~= nil,
    "a rev is quoted only when it does not start as a word: " .. rev
  )
  T.eq(text:find("compressor #" .. comp, 1, true) ~= nil, true, "the compressor and its id")
  T.eq(text:find("gain #" .. gain, 1, true) ~= nil, true, "the gain and its id")
  local applied = paw.chain.apply(h, text)
  eq(applied.applied, false, "nothing to change")
  eq(applied.message, "the text is the chain: nothing changed", "the message")
end)

test("a value at its default is the same with or without its key, and makes no undo step", function()
  local _, comp, gain, h = part()
  local plain =
    paw.chain.apply(h, "chain 1\ncompressor #" .. comp .. " ratio=2\ngain #" .. gain .. "\n", { force = true })
  eq(plain.message, "the text is the chain: nothing changed", "a default named in the text")
  paw.chain.apply(h, "chain 1\ncompressor #" .. comp .. " ratio=3\ngain #" .. gain .. "\n", { force = true })
  api.undo_checkpoint()
  api.device_set_param(comp, "ratio", 2)
  api.undo_checkpoint()
  eq(api.device_get(comp).params.ratio, 2, "the default is kept")
  local applied = paw.chain.apply(h, paw.chain.text(h))
  eq(applied.message, "the text is the chain: nothing changed", "a kept default and a text without it")
  eq(applied.applied, false, "nothing applied")
  T.keys("u")
  eq(api.device_get(comp).params.ratio, 3, "u takes back the change to the default, not an empty step")
end)

test("an apply changes a value, adds and removes devices, and one u takes it back", function()
  local t, comp, gain, h = part()
  local before = paw.chain.text(h)
  local text = before
    :gsub("compressor #" .. comp, "compressor #" .. comp .. " ratio=6")
    :gsub("gain #" .. gain .. "\n", "limiter\n")
  local applied = paw.chain.apply(h, text)
  eq(applied.applied, true, "applied: " .. applied.message)
  eq(applied.changes[1], "changed #" .. comp .. " ratio 2 to 6", "the change of the value")
  eq(#applied.changes, 3, "a change, an add and a remove: " .. table.concat(applied.changes, ", "))
  eq(paw.ui.message.text, applied.message, "on the message line")
  eq(api.device_get(comp).params.ratio, 6, "the compressor's ratio")
  local kinds = {}
  for _, id in ipairs(api.part_get(t.id).devices) do
    kinds[#kinds + 1] = api.device_get(id).kind
  end
  eq(table.concat(kinds, " "), "compressor limiter", "the devices")
  T.keys("u")
  eq(paw.chain.text(h), before, "one u: the chain as it was")
end)

test("an apply of a text read before a change is refused, and force applies it", function()
  local _, comp, _, h = part()
  local old = paw.chain.text(h)
  paw.chain.apply(h, (old:gsub("compressor #" .. comp, "compressor #" .. comp .. " ratio=4")))
  local stale = paw.chain.apply(h, (old:gsub("compressor #" .. comp, "compressor #" .. comp .. " ratio=8")))
  eq(stale.applied, false, "refused")
  eq(stale.stale, true, "stale")
  eq(stale.message:find("read it again, or apply with force", 1, true) ~= nil, true, "the message: " .. stale.message)
  eq(api.device_get(comp).params.ratio, 4, "the newer value stays")
  local forced =
    paw.chain.apply(h, (old:gsub("compressor #" .. comp, "compressor #" .. comp .. " ratio=8")), { force = true })
  eq(forced.applied, true, "force applies")
  eq(api.device_get(comp).params.ratio, 8, "the value of the text")
end)

test("a dry run says what would change and changes nothing; a text with an error changes nothing", function()
  local _, comp, _, h = part()
  local text = paw.chain.text(h):gsub("compressor #" .. comp, "compressor #" .. comp .. " ratio=6")
  local dry = paw.chain.apply(h, text, { dry_run = true })
  eq(dry.applied, false, "not applied")
  eq(dry.message, "would apply: changed #" .. comp .. " ratio 2 to 6", "the message")
  eq(api.device_get(comp).params.ratio or 2, 2, "the ratio stays")
  local bad = paw.chain.apply(h, "chain 1\ncompressor #" .. comp .. " ratio=x\n")
  eq(bad.message, "the text has 1 error: nothing changed", "the message")
  eq(bad.diagnostics[1].code, "E203", "the diagnostic")
end)

test("paw chain test passes the checks of each bundled chain template", function()
  T.fresh()
  local templates = paw.store.list("rack")
  eq(#templates >= 3, true, "paw gives rack templates")
  local cli = require("paw.chain_cli")
  for _, template in ipairs(templates) do
    local text = paw.store.read(template)
    local request = api.json_encode({ verb = "test", text = text, file = template.file })
    local out, code = cli.run(request)
    eq(code, 0, template.file .. ": " .. out)
    local lint = cli.run(api.json_encode({ verb = "lint", text = text, file = template.file }))
    eq(lint, "", template.file .. " has no lint")
  end
end)

test("paw chain fmt keeps the comment that names the key of a device in a rack template", function()
  local cli = require("paw.chain_cli")
  local text = 'chain 1 "Duck"\ncompressor   ratio=4 -- key Kick\ngain\n'
  local out, code = cli.run(api.json_encode({ verb = "fmt", text = text, file = "Duck.chain" }))
  eq(code, 0, "it formats")
  eq(out, 'chain 1 "Duck"\ncompressor ratio=4 -- key Kick\ngain\n', "the comment stays at the end of the line")
end)

test("an apply that changes only the macros of a rack changes them, and one u takes it back", function()
  T.fresh()
  local t = paw.add_part({ name = "Amp" })
  local sat = t:add_device("saturation").id
  local h = { part = t.id }
  local rack = paw.chain.wrap(paw.chain.of(h), { sat }, "chain").id
  api.undo_checkpoint()
  local text = paw.chain.text(h):gsub("\n$", "")
  local with = text .. '\n  mods\n    macro "Drive" value=40% -> #' .. sat .. ".drive +6dB\n"
  local applied = paw.chain.apply(h, with, { force = true })
  eq(applied.message, "applied: changed the modulators of rack #" .. rack, "the message")
  eq(
    paw.chain.text(h):find('macro #%d+ "Drive" value=40%% %-> #' .. sat .. "%.drive %+6dB") ~= nil,
    true,
    paw.chain.text(h)
  )
  T.keys("u")
  eq(paw.chain.text(h):find("macro", 1, true), nil, "one u takes the macro back")
end)

test("paw chain test fails a chain with a device that paw silenced, with no checks", function()
  T.fresh()
  api.test_devices()
  local parts = #api.part_list()
  local cli = require("paw.chain_cli")
  for kind, why in pairs({ ["test.nan"] = "not finite numbers", ["test.panic"] = "crashed" }) do
    local text = "chain 1\n" .. kind .. " fail=1\n"
    local out, code = cli.run(api.json_encode({ verb = "test", text = text, file = "bad.chain" }))
    eq(code, 1, kind .. " fails: " .. out)
    eq(out:find(why, 1, true) ~= nil, true, kind .. ": it says why: " .. out)
    eq(#api.part_list(), parts, kind .. ": the test parts are gone")
  end
end)
