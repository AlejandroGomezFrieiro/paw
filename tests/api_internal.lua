local T = ...
local test, eq = T.test, T.eq

local function lines_of(path)
  local out = {}
  for line in io.lines(path) do
    out[#out + 1] = line
  end
  return out
end

local function listing(command)
  local out = {}
  local pipe = io.popen(command)
  for path in pipe:lines() do
    out[#out + 1] = path
  end
  pipe:close()
  return out
end

local function tagged(path)
  for _, line in ipairs(lines_of(path)) do
    if not line:match("^%-%-") then return false end
    if line:match("^%-%-+%s*@internal%s*$") then return true end
  end
  return false
end

local function internal_modules()
  local out = {}
  for _, path in ipairs(listing("find runtime/lua/paw -name '*.lua' -o -name '*.tl'")) do
    if tagged(path) then
      local name = path:match("^runtime/lua/(.*)%.%w+$"):gsub("/init$", ""):gsub("/", ".")
      out[name] = true
    end
  end
  return out
end

test("the reference lists no internal module, and no function with the tag", function()
  local internal = internal_modules()
  local page = T.read_file("docs/reference/api.md")
  for name in pairs(internal) do
    eq(page:find("## Module " .. name .. "\n", 1, true), nil, name .. " is not in api.md")
  end
  local meta = T.read_file("runtime/types/paw.lua")
  for name in pairs(internal) do
    eq(meta:find("---@class " .. name .. "\n", 1, true), nil, name .. " is not in the LuaLS file")
  end
  local apidoc = assert(loadfile("tools/apidoc.lua"))("module")
  local model = apidoc.model()
  local hidden = 0
  for _, f in ipairs(model.functions) do
    if f.internal then
      hidden = hidden + 1
      eq(page:find("`" .. f.name .. "(", 1, true), nil, f.name .. " is not in api.md")
      eq(meta:find("function " .. f.name .. "(", 1, true), nil, f.name .. " is not in the LuaLS file")
    end
  end
  eq(hidden > 0, true, "the generator saw functions with the tag")
end)

test("no bundled extension requires an internal module", function()
  local internal = internal_modules()
  local found = {}
  local files = listing("find extensions -name '*.lua' -o -name '*.tl'")
  for _, path in ipairs(files) do
    local base = path:match("[^/]+$")
    if not (base:match("^tests") or path:find("/tests/", 1, true)) then
      for _, line in ipairs(lines_of(path)) do
        for name in line:gmatch("require%s*%(?%s*[\"']([%w_.]+)[\"']") do
          if internal[name] then found[#found + 1] = path .. " requires " .. name end
        end
      end
    end
  end
  table.sort(found)
  eq(table.concat(found, "\n"), "", "extensions use the public forms")
  eq(#files > 100, true, "the scan found the extensions")
end)

test("paw.cmdline.ran records a line for @: and for the history of the command line", function()
  T.start()
  paw.cmdline.history.set("cmdline", {})
  T.after(function() paw.cmdline.history.set("cmdline", {}) end)
  local said = {}
  paw.command("apiint.say", function(ctx) said[#said + 1] = ctx.args[1] or "" end)
  T.after(function() paw.commands.remove("apiint.say") end)
  paw.cmdline.ran("apiint.say first")
  T.keys("@:")
  eq(said, { "first" }, "@: runs the line again")
  T.keys(":<Up>")
  eq(paw.ui.prompt().before, "apiint.say first", "the prompt offers it with Up")
  T.keys("<Esc>")
  eq(paw.ui.prompt(), nil, "and Esc closes the prompt")
end)

test("the history keeps a line once in a row, and not an empty line", function()
  local history = paw.cmdline.history
  history.set("apiint", {})
  T.after(function() history.set("apiint", {}) end)
  history.remember("apiint", "a")
  history.remember("apiint", "a")
  history.remember("apiint", "")
  history.remember("apiint", "b")
  history.remember("apiint", "a")
  eq(history.lines("apiint"), { "a", "b", "a" }, "the lines in order")
  local list = history.lines("apiint")
  history.set("apiint", { "x" })
  eq(list, { "x" }, "set keeps the list that a prompt that is open holds")
  eq(history.all().apiint, list, "all gives the same lists")
  eq(history.lines("apiint nothing"), {}, "a prompt with no lines has an empty list")
  history.set("apiint nothing", {})
end)

test("paw.ui.prompt gives the text and the candidates of the prompt that is open", function()
  T.start()
  eq(paw.ui.prompt(), nil, "no prompt, no state")
  paw.ui.input({ prompt = "Name: ", text = "Bass" }, function() end)
  T.after(function() T.keys("<Esc>") end)
  local state = paw.ui.prompt()
  eq(state.prompt, "Name: ", "what it asks")
  eq(state.before, "Bass", "the text before the caret")
  eq(state.after, "", "and after it")
  T.keys("<Left><Left>")
  state = paw.ui.prompt()
  eq({ state.before, state.after }, { "Ba", "ss" }, "the caret moved")
end)
