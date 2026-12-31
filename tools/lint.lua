-- The runner of the text lints of paw. It walks the files of the tree once,
-- gives each file to the rules that want it, and prints the problems of
-- each rule. Plain LuaJIT runs it (the pre-commit hook, the flake's `lint`
-- check), and so does paw (the suite's tests/lint.lua).
--
--   luajit tools/lint.lua                run every rule
--   luajit tools/lint.lua part grid      run only the named rules
--   luajit tools/lint.lua part counts    print the uses of one rule, as lines of its allow-list
--   luajit tools/lint.lua layers graph   print the graph of the layers
--
-- A rule is a file of tools/lint/ that returns a table (see M.RULES):
--
--   name      the word that the command line and the problems use
--   ok        the line that the runner prints when the rule finds nothing
--   wants     function(path) -> boolean: the files that the rule reads
--   allowed   the path of its allow-list, when it has one
--
-- A count rule also has `uses(text)`, which gives the line of each use in
-- a text, and `what` and `fix`, the words of its problem. The runner
-- compares the uses of each file with the allow-list. A tree rule has
-- `check(ctx)` instead, and finds its problems from the files it is given.
--
-- An allow-list has one line `<key> <count> <reason>` for each use that
-- stays. A count that goes up fails. A count that goes down fails until its
-- line is made smaller, so the list only gets shorter. A line with no
-- reason fails.
local M = {}

M.RULES = {
  "part",
  "zoom",
  "grid",
  "write",
  "selection",
  "privatepath",
  "chaindeps",
  "limitwrap",
  "testlint",
  "layers",
  "listkeys",
  "xdg",
  "testhelpers",
  "internal",
  "notetime",
  "signs",
}

local function read(path)
  local f = io.open(path, "rb")
  if not f then return nil end
  local text = f:read("*a")
  f:close()
  return text
end

local function lines_of(cmd)
  local out = {}
  local pipe = assert(io.popen(cmd))
  for line in pipe:lines() do
    out[#out + 1] = line
  end
  pipe:close()
  return out
end

local function quote(path) return "'" .. path:gsub("'", "'\\''") .. "'" end

--- Every file under `root`, relative to it, sorted. For a folder that git
--- does not keep (a test's scratch folder, the source of the flake).
function M.find_files(root)
  local cmd = "cd "
    .. quote(root)
    .. " && find . -type f -not -path './.git/*' -not -path '*/target/*' -not -path '*/node_modules/*' 2>/dev/null | sort"
  local out = {}
  for _, path in ipairs(lines_of(cmd)) do
    out[#out + 1] = path:sub(3)
  end
  return out
end

--- The files that git keeps in the checkout at `root`, sorted. Falls back
--- to `M.find_files` when `root` is not the top of a git checkout.
function M.tracked(root)
  local top = lines_of("cd " .. quote(root) .. " && git rev-parse --show-toplevel 2>/dev/null")[1]
  local here = lines_of("cd " .. quote(root) .. " && pwd -P")[1]
  if not top or top ~= here then return M.find_files(root) end
  local out = lines_of("cd " .. quote(root) .. " && git -c core.quotepath=off ls-files 2>/dev/null")
  table.sort(out)
  return out
end

--- The allow-list at `path` under `root`: `{ [key] = { count, line, reason } }`,
--- or nil and a problem line. A missing file is an empty list unless `required`.
function M.read_allowed(root, path, required)
  local text = read(root .. "/" .. path)
  if not text then
    if required then return nil, path .. " is missing" end
    return {}
  end
  local out = {}
  local n = 0
  for line in (text .. "\n"):gmatch("([^\n]*)\n") do
    n = n + 1
    if not (line:match("^%s*#") or line:match("^%s*$")) then
      local key, count, reason = line:match("^(%S+)%s+(%d+)%s+(%S.*)$")
      if not key then return nil, string.format("%s:%d: not `<key> <count> <reason>`: %s", path, n, line) end
      if out[key] then return nil, string.format("%s:%d: `%s` is also on line %d", path, n, key, out[key].line) end
      out[key] = { count = tonumber(count), line = n, reason = reason }
    end
  end
  return out
end

--- The rules, loaded from tools/lint/ under `base` (default "tools/lint"),
--- in the order of M.RULES. `names` picks some of them.
function M.load(names, base)
  base = base or "tools/lint"
  local out = {}
  local want = names and #names > 0 and {}
  for _, name in ipairs(names or {}) do
    want[name] = true
  end
  for _, name in ipairs(M.RULES) do
    if not want or want[name] then
      local rule = dofile(base .. "/" .. name .. ".lua")
      rule.name = name
      out[#out + 1] = rule
    end
  end
  return out
end

--- The problems of a count rule for the files it wants: each a line.
local function scan(root, rule, paths, texts)
  local allowed, err = M.read_allowed(root, rule.allowed)
  if not allowed then return { err } end
  local problems, seen = {}, {}
  for _, path in ipairs(paths) do
    local uses = rule.uses(texts[path])
    local allow = allowed[path]
    seen[path] = true
    local limit = allow and allow.count or 0
    if #uses > limit then
      problems[#problems + 1] = string.format(
        "%s:%d: %d use%s of %s, %d allowed. %s",
        path,
        uses[1],
        #uses,
        #uses == 1 and "" or "s",
        rule.what,
        limit,
        rule.fix
      )
    elseif allow and #uses < limit then
      problems[#problems + 1] =
        string.format("%s:%d: %d now: make the line `%s %d ...`", rule.allowed, allow.line, #uses, path, #uses)
    end
  end
  for path, allow in pairs(allowed) do
    if not seen[path] then
      problems[#problems + 1] = string.format("%s:%d: %s is gone: remove the line", rule.allowed, allow.line, path)
    end
  end
  table.sort(problems)
  return problems
end

--- The uses of a count rule today, as lines of its allow-list with no reason.
local function counts(rule, paths, texts)
  local out = {}
  for _, path in ipairs(paths) do
    local uses = rule.uses(texts[path])
    if #uses > 0 then out[#out + 1] = path .. " " .. #uses end
  end
  return out
end

local function context(root, paths)
  return {
    root = root,
    files = paths,
    read = function(path) return read(root .. "/" .. path) or "" end,
    allowed = function(path, required) return M.read_allowed(root, path, required) end,
  }
end

--- Run `rules` on `files` (relative to `root`). Each file is read once, for
--- all the count rules that want it. Gives `{ { rule, problems, extra } }`
--- in the order of `rules`. With `mode` "counts" it gives the lines of the
--- allow-list of each count rule in `problems` instead.
function M.run(root, files, rules, mode)
  local wanted, texts = {}, {}
  for _, rule in ipairs(rules) do
    wanted[rule.name] = {}
  end
  for _, path in ipairs(files) do
    for _, rule in ipairs(rules) do
      if rule.wants(path) then
        local list = wanted[rule.name]
        list[#list + 1] = path
        if rule.uses and texts[path] == nil then texts[path] = read(root .. "/" .. path) or "" end
      end
    end
  end
  local results = {}
  for _, rule in ipairs(rules) do
    local paths = wanted[rule.name]
    local result = { rule = rule }
    if rule.uses then
      if mode == "counts" then
        result.problems = counts(rule, paths, texts)
      else
        result.problems = scan(root, rule, paths, texts)
      end
    else
      result.problems, result.extra = rule.check(context(root, paths), mode)
    end
    results[#results + 1] = result
  end
  return results
end

--- The problems of one rule at `root`, for a test: it walks `root` with
--- `M.find_files`.
function M.check(root, name)
  local rules = M.load({ name })
  return M.run(root, M.find_files(root), rules)[1].problems
end

local function main()
  local args = {}
  for i = 1, #arg do
    args[i] = arg[i]
  end
  local mode
  if args[#args] == "counts" or args[#args] == "graph" then mode = table.remove(args) end
  if mode and #args ~= 1 then
    io.stderr:write("lint: `" .. mode .. "` takes one rule\n")
    os.exit(2)
  end
  local rules = M.load(args)
  for _, name in ipairs(args) do
    local found = false
    for _, rule in ipairs(rules) do
      found = found or rule.name == name
    end
    if not found then
      io.stderr:write("lint: no rule `" .. name .. "`; the rules are " .. table.concat(M.RULES, ", ") .. "\n")
      os.exit(2)
    end
  end
  local files = M.tracked(".")
  local results = M.run(".", files, rules, mode)
  if mode then
    local result = results[1]
    if mode == "graph" and result.rule.name ~= "layers" then
      io.stderr:write("lint: the rule `" .. result.rule.name .. "` has no graph\n")
      os.exit(2)
    end
    local out = result.problems
    io.write(type(out) == "table" and table.concat(out, "\n") .. "\n" or out)
    os.exit(0)
  end
  local failed = 0
  for _, result in ipairs(results) do
    if #result.problems > 0 then
      failed = failed + 1
      print(
        string.format("lint %s: %d problem%s", result.rule.name, #result.problems, #result.problems == 1 and "" or "s")
      )
      for _, line in ipairs(result.problems) do
        print(line)
      end
    end
  end
  if failed > 0 then os.exit(1) end
  for _, result in ipairs(results) do
    print(string.format("lint %s: %s", result.rule.name, result.rule.ok(result.extra)))
  end
end

if arg and arg[0] and arg[0]:match("lint%.lua$") and not paw then main() end

return M
