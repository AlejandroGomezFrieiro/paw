--- The Lua heap of the kernel by owner: each module of package.loaded, the
--- registry of the C side and the globals are roots. A walk from a root
--- follows tables, metatables, the upvalues of functions and the stacks of
--- coroutines. It stops at the table of another module, at `_G` and at the
--- standard libraries. One breadth-first walk from all roots at once gives
--- each object to the nearest root. The owner name adds the first two named
--- steps from the root: a field with a string key or an upvalue, for
--- example `paw.keymap/mappings/restore`. The values of each node of
--- `paw.derived` are a root of their own before the modules, named
--- `(derived) <node>`, because one module keeps the values of all nodes.
---
--- The bytes are an estimate from the layout of LuaJIT on 64 bits (a table
--- header, 8 bytes for an array slot, 24 for a hash node, a string header,
--- a closure and its upvalues). Userdata and cdata count only their header.
--- The result also gives `collectgarbage("count")`, so that the reader can
--- see how much of the heap the estimate covers.
---
---   paw.eval(<this file>, depth)  (bench/profile/drive.py, scenario heap)
--- It gives a JSON object: {heap_kb, walked_kb, objects, owners: [...]}.
--- `depth` (default 2) groups module names by their first parts.
local depth = tonumber((...)) or 2

local TABLE, ARRAY_SLOT, HASH_NODE = 64, 8, 24
local STRING = 24
local CLOSURE, UPVALUE = 40, 48
local USERDATA = 40
local THREAD = 200

local function pow2(n)
  local p = 1
  while p < n do
    p = p * 2
  end
  return p
end

local function table_bytes(t)
  local n = 0
  while rawget(t, n + 1) ~= nil do
    n = n + 1
  end
  local hash = 0
  for k in next, t do
    if not (type(k) == "number" and k >= 1 and k <= n and k % 1 == 0) then hash = hash + 1 end
  end
  return TABLE + (n > 0 and ARRAY_SLOT * pow2(n + 1) or 0) + (hash > 0 and HASH_NODE * pow2(hash) or 0)
end

local boundary = {}
for _, lib in ipairs({
  "_G",
  "package",
  "string",
  "table",
  "math",
  "io",
  "os",
  "debug",
  "coroutine",
  "bit",
  "jit",
  "ffi",
}) do
  local m = package.loaded[lib]
  if m ~= nil then boundary[m] = lib end
end
boundary[_G] = "_G"

local module_of = {}
local roots = {}
for name, m in pairs(package.loaded) do
  if (type(m) == "table" or type(m) == "function") and not boundary[m] then
    if module_of[m] == nil then
      module_of[m] = name
      roots[#roots + 1] = { name = name, value = m }
    end
  end
end
table.sort(roots, function(a, b) return a.name < b.name end)

local registry_rest = {}
for k, v in pairs(debug.getregistry()) do
  if not module_of[v] and not boundary[v] and v ~= package.loaded then
    registry_rest[#registry_rest + 1] = v
    registry_rest[#registry_rest + 1] = k
  end
end
roots[#roots + 1] = { name = "(registry)", value = registry_rest }
local globals = {}
for k, v in pairs(_G) do
  if not module_of[v] and not boundary[v] then globals[k] = v end
end
roots[#roots + 1] = { name = "(globals)", value = globals }

local owner = {}

local function size_of(v, kind)
  if kind == "table" then
    return table_bytes(v)
  elseif kind == "string" then
    return STRING + #v + 1
  elseif kind == "function" then
    local i, ups = 1, 0
    while debug.getupvalue(v, i) ~= nil do
      i, ups = i + 1, ups + 1
    end
    return CLOSURE + 8 * ups + UPVALUE * ups
  elseif kind == "thread" then
    return THREAD
  elseif kind == "userdata" or kind == "cdata" then
    return USERDATA
  end
  return 0
end

local walkable = { table = true, ["function"] = true, userdata = true, thread = true, string = true, cdata = true }

local function short(name)
  if #name > 24 then return name:sub(1, 24) end
  return name
end

local function module_group(name)
  if name:sub(1, 1) == "(" then return name end
  local parts = {}
  for p in name:gmatch("[^%.]+") do
    parts[#parts + 1] = p
    if #parts == depth then break end
  end
  return table.concat(parts, ".")
end

local queue_obj, queue_label, queue_hops = {}, {}, {}
local head_i, tail_i = 1, 0
local function push(x, label, hops)
  if walkable[type(x)] and owner[x] == nil and not boundary[x] and not module_of[x] then
    owner[x] = label
    tail_i = tail_i + 1
    queue_obj[tail_i], queue_label[tail_i], queue_hops[tail_i] = x, label, hops
  end
end

collectgarbage()
collectgarbage()
local heap_kb = collectgarbage("count")

local function upvalue(fn, wanted)
  local i = 1
  while true do
    local name, x = debug.getupvalue(fn, i)
    if name == nil then
      return nil
    elseif name == wanted then
      return x
    end
    i = i + 1
  end
end

local derived = package.loaded["paw.derived"]
local cores = derived and upvalue(derived.node, "cores")
for _, core in ipairs(cores or {}) do
  local label = "(derived) " .. tostring(core.spec.name)
  owner[core.entries] = label
  tail_i = tail_i + 1
  queue_obj[tail_i], queue_label[tail_i], queue_hops[tail_i] = core.entries, label, 2
end

for _, r in ipairs(roots) do
  owner[r.value] = r.name
  tail_i = tail_i + 1
  queue_obj[tail_i], queue_label[tail_i], queue_hops[tail_i] = r.value, module_group(r.name), 0
end

while head_i <= tail_i do
  local v, label, hops = queue_obj[head_i], queue_label[head_i], queue_hops[head_i]
  queue_obj[head_i], queue_label[head_i] = nil, nil
  head_i = head_i + 1
  owner[v] = label
  local kind = type(v)
  local function named(name)
    if hops < 2 and name then return label .. "/" .. short(name), hops + 1 end
    return label, hops
  end
  if kind == "table" then
    for k, x in next, v do
      push(k, label, hops)
      local l, h = named(type(k) == "string" and k or nil)
      push(x, l, h)
    end
    push(debug.getmetatable(v), label, hops)
  elseif kind == "function" then
    local i = 1
    while true do
      local name, x = debug.getupvalue(v, i)
      if name == nil then break end
      local l, h = named(name ~= "" and name or nil)
      push(x, l, h)
      i = i + 1
    end
  elseif kind == "userdata" then
    push(debug.getmetatable(v), label, hops)
  elseif kind == "thread" then
    local level = 0
    while debug.getinfo(v, level, "f") do
      local i = 1
      while true do
        local name, x = debug.getlocal(v, level, i)
        if name == nil then break end
        push(x, label, hops)
        i = i + 1
      end
      level = level + 1
    end
  end
end

local bytes, counts, kinds = {}, {}, {}
local total, objects = 0, 0
for v, name in pairs(owner) do
  local kind = type(v)
  local b = size_of(v, kind)
  bytes[name] = (bytes[name] or 0) + b
  counts[name] = (counts[name] or 0) + 1
  kinds[name] = kinds[name] or {}
  kinds[name][kind] = (kinds[name][kind] or 0) + b
  total = total + b
  objects = objects + 1
end

local function json_string(text)
  return '"' .. text:gsub('[%c"\\\128-\255]', function(c) return string.format("\\u%04x", c:byte()) end) .. '"'
end

local list = {}
for name, b in pairs(bytes) do
  list[#list + 1] = { name = name, kb = b / 1024, objects = counts[name], kinds = kinds[name] }
end
table.sort(list, function(a, b) return a.kb > b.kb end)

local out = {}
for i = 1, math.min(#list, 400) do
  local e = list[i]
  local ks = {}
  for k, b in pairs(e.kinds) do
    ks[#ks + 1] = string.format('"%s":%d', k, math.floor(b / 1024 + 0.5))
  end
  out[i] = string.format(
    '{"owner":%s,"kb":%d,"objects":%d,"kinds_kb":{%s}}',
    json_string(e.name),
    math.floor(e.kb + 0.5),
    e.objects,
    table.concat(ks, ",")
  )
end
return string.format(
  '{"heap_kb":%d,"walked_kb":%d,"objects":%d,"owners":[%s]}',
  math.floor(heap_kb + 0.5),
  math.floor(total / 1024 + 0.5),
  objects,
  table.concat(out, ",")
)
