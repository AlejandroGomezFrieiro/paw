local api = require("paw.api")
local type types = require("paw.types")
local lint = require("paw.chain_lint")

--- The render checks of the chain language: the lines of the `checks`
--- block of a text, measured on a render of a test signal through the
--- chain, offline. paw makes a part with a clip of the signal, applies
--- the text to it, renders the part before its fader, and takes the part
--- away again.
---
---   latency <= 6ms                 the latency of the chain
---   gain pink -20dB = 0dB +- 1dB   the power out less the power in
---   peak <= -1dB                   the loudest sample out, for pink at -20 dB
---
--- Pink noise at -20 dB is rendered once in any case: a sample that is
--- not a number or is endless fails the test, and so does a device that
--- put one out.
local record Test
  --- The result of one check: the value measured in the unit of the
  --- check, and whether it passed.
  record Result
    line: integer
    text: string
    measured: number
    unit: string
    passed: boolean
    message: string
  end
  --- What `paw.chain_test.run` gives.
  record Tested
    passed: boolean
    results: {Result}
    diagnostics: {types.ChainDiagnostic}
    message: string
  end
end

local RATE <const> = 48000
local SECONDS <const> = 2

--- A test signal: `pink` noise or a `sine` of 1 kHz, its power at `level`
--- dB, of SECONDS at RATE. The pink noise is the same on each run: a
--- fixed seed.
local function signal(kind: string, level: number): {number}
  local out: {number} = {}
  local seed = 22222
  local function noise(): number
    seed = (seed * 16807) % 2147483647
    return seed / 1073741823.5 - 1
  end
  local rows: {number} = {0, 0, 0, 0, 0, 0, 0, 0}
  local sum = 0.0
  for i = 1, RATE * SECONDS do
    local v: number
    if kind == "sine" then
      v = math.sin(2 * math.pi * 1000 * (i - 1) / RATE)
    else
      local n = i - 1
      local row = 1
      while row < #rows and n % 2 == 1 do
        n = n // 2
        row = row + 1
      end
      rows[row] = noise()
      v = 0
      for _, r in ipairs(rows) do
        v = v + r
      end
    end
    out[i] = v
    sum = sum + v * v
  end
  local scale = 10 ^ (level / 20) / math.sqrt(sum / #out)
  for i = 1, #out do
    out[i] = math.max(-1, math.min(1, out[i] * scale))
  end
  return out
end

local function u16(v: integer): string
  return string.char(v % 256, (v // 256) % 256)
end

local function u32(v: integer): string
  return u16(v % 65536) .. u16(v // 65536)
end

--- Write `samples` as a 16-bit stereo WAV file at `path`.
local function write_wav(path: string, samples: {number})
  local data: {string} = {}
  for i, v in ipairs(samples) do
    local s = math.floor(v * 32767 + 0.5)
    local frame = u16(s < 0 and s + 65536 or s)
    data[i] = frame .. frame
  end
  local body = table.concat(data)
  local head = "RIFF" .. u32(36 + #body) .. "WAVEfmt " .. u32(16) .. u16(1) .. u16(2) .. u32(RATE) .. u32(RATE * 4)
  api.fs_write(path, head .. u16(4) .. u16(16) .. "data" .. u32(#body) .. body)
end

local function db(linear: number): number
  if linear <= 0 then
    return -math.huge
  end
  return 20 * math.log(linear, 10)
end

local function holds(measured: number, check: types.ChainCheck): boolean
  local want = check.expected.value
  local slack = check.tolerance and check.tolerance.value or 0
  if check.compare == "<" then
    return measured < want + slack
  elseif check.compare == "<=" then
    return measured <= want + slack
  elseif check.compare == ">" then
    return measured > want - slack
  elseif check.compare == ">=" then
    return measured >= want - slack
  end
  return math.abs(measured - want) <= slack + 1e-9
end

--- The signal of a check (`gain pink -20dB`) and its level in dB: pink
--- noise at -20 dB when the check names none.
local function signal_of(check: types.ChainCheck): string, number
  local kind, level = "pink", -20.0
  for at = 2, #check.subject do
    local word = check.subject[at]
    local number = tonumber((word:gsub("dB$", "")))
    if number then
      level = number
    elseif word == "pink" or word == "sine" then
      kind = word
    else
      return nil, 0
    end
  end
  return kind, level
end

--- A render of a part: its peak and its power in dB, and the samples
--- that are not finite.
local record Rendered
  peak: number
  power: number
  nonfinite: integer
  silenced: {types.RenderSilenced}
end

--- The power in dB of the left channel of a 16-bit stereo WAV file.
local function power(path: string): number
  local file = io.open(path, "rb")
  if not file then
    return -math.huge
  end
  local data = file:read("a")
  file:close()
  local at = data:find("data", 1, true) + 8
  local sum, count = 0.0, 0
  for i = at, #data - 3, 4 do
    local lo, hi = data:byte(i, i + 1)
    local v = lo + hi * 256
    if v >= 32768 then
      v = v - 65536
    end
    sum = sum + (v / 32768) ^ 2
    count = count + 1
  end
  return count > 0 and 10 * math.log(math.max(sum / count, 1e-30), 10) or -math.huge
end

local record Bench
  dir: string
  part: integer
  files: {string}
  renders: {string: Rendered}
end

local function render(bench: Bench, kind: string, level: number): Rendered, string
  local key = kind .. " " .. level
  if bench.renders[key] then
    return bench.renders[key]
  end
  local file = ("%s/%s%d.wav"):format(bench.dir, kind, math.floor(-level))
  write_wav(file, signal(kind, level))
  bench.files[#bench.files + 1] = file
  local beats = api.tempo_beat(SECONDS)
  local clip = api.clip_add(bench.part, {file = file, start = 0, length = beats})
  local out = ("%s/out.wav"):format(bench.dir)
  local ok, result = pcall(
    api.render,
    out,
    {parts = {bench.part}, tap = "pre", bits = 16, dither = false, start = 0, ["end"] = beats, tail = 0}
  ) as (boolean, types.RenderResult)
  api.clip_remove(clip)
  bench.files[#bench.files + 1] = out
  if not ok then
    return nil, tostring(result)
  end
  local rendered: Rendered = {
    peak = db(result.peak), power = power(out), nonfinite = result.nonfinite, silenced = result.silenced or {}
  }
  bench.renders[key] = rendered
  return rendered
end

local function measure(bench: Bench, check: types.ChainCheck, before: Bench): number, string, string
  local what = check.subject[1]
  if what == "latency" and #check.subject == 1 then
    local meters = api.chain_meters({part = bench.part})
    return meters.latency / 1000, "ms", nil
  end
  local kind, level = signal_of(check)
  if what == "peak" and kind then
    local out, err = render(bench, kind, level)
    return out and out.peak, "dB", err
  elseif what == "gain" and kind then
    local out, err = render(bench, kind, level)
    if not out then
      return nil, "dB", err
    end
    local dry, why = render(before, kind, level)
    return dry and out.power - dry.power, "dB", why
  end
  return nil,
    nil,
    ("paw cannot measure `%s`: it measures latency, gain [pink|sine] [level] and peak [pink|sine] [level]"):format(
      table.concat(check.subject, " ")
    )
end

local function shown(value: number, unit: string): string
  if unit == "ms" then
    return ("%.2fms"):format(value * 1000)
  end
  return ("%.2fdB"):format(value)
end

local function failed(text: string, count: integer, message: string): Test.Result
  return {line = 0, text = text, measured = count, unit = "", passed = false, message = message}
end

--- Measure each check of `linted` on `bench`, then render pink noise at
--- -20 dB for the samples that are not finite.
local function check_all(tested: Test.Tested, linted: types.ChainLinted, bench: Bench, dry: Bench)
  for _, check in ipairs(linted.checks) do
    local measured, unit, err = measure(bench, check, dry)
    local result: Test.Result = {
      line = check.line, text = check.text, measured = measured, unit = unit, passed = false, message = err
    }
    if measured then
      result.passed = holds(measured, check)
      result.message = ("%s %s (measured %s)"):format(
        result.passed and "pass" or "FAIL", check.text, shown(measured, unit)
      )
    end
    tested.results[#tested.results + 1] = result
  end
  local _, err = render(bench, "pink", -20)
  if err then
    tested.results[#tested.results + 1] = failed("render", 0, "FAIL the render of pink noise: " .. err)
  end
  local nonfinite = 0
  local silenced: {integer: types.SilenceReason} = {}
  for _, rendered in pairs(bench.renders) do
    nonfinite = nonfinite + rendered.nonfinite
    for _, s in ipairs(rendered.silenced) do
      silenced[s.device] = s.reason
    end
  end
  if nonfinite > 0 then
    tested.results[#tested.results + 1] = failed(
      "finite", nonfinite, ("FAIL %d samples are not finite numbers"):format(nonfinite)
    )
  end
  local why: {types.SilenceReason: string} = {
    panicked = "crashed while it processed",
    not_finite = "put out samples that are not finite numbers",
  }
  for device, reason in pairs(silenced) do
    tested.results[#tested.results + 1] = failed(
      "silenced", device, ("FAIL device #%d %s, and paw silenced it"):format(device, why[reason])
    )
  end
end

--- The diagnostics of `text`. With `part`, a part graph (version 2) is
--- checked against that part: each lane, each end in another part, and
--- each route, as an apply to the part checks them.
local function diagnose(text: string, part: integer): types.ChainLinted
  local linted = api.chain_lint(text, {part = part})
  for _, d in ipairs(lint.routes(text, linted, part)) do
    linted.diagnostics[#linted.diagnostics + 1] = d
  end
  return linted
end

--- Run the checks of `text`: apply it to a new part, render the test
--- signals, and compare. A part graph (version 2) gives the inserts of its
--- head. The parts and files go again after the checks, also when one
--- fails with an error.
function Test.run(text: string, part?: integer): Test.Tested
  local linted = diagnose(text, part)
  local tested: Test.Tested = {passed = true, results = {}, diagnostics = linted.diagnostics, message = ""}
  for _, d in ipairs(linted.diagnostics) do
    if d.severity == "error" then
      tested.passed = false
      tested.message = "the text has an error: no check ran"
      return tested
    end
  end
  local dir = ("%s/chain-test-%d"):format(api.env().state_dir, api.env().pid)
  local benches: {Bench} = {}
  local ok, err = pcall(
    function()
      api.fs_mkdir(dir)
      local dry: Bench = {
        dir = dir .. "/dry", part = api.part_add({name = "chain test (dry)"}), files = {}, renders = {}
      }
      benches[#benches + 1] = dry
      api.fs_mkdir(dry.dir)
      local bench: Bench = {dir = dir, part = api.part_add({name = "chain test"}), files = {}, renders = {}}
      benches[#benches + 1] = bench
      local applied = api.chain_apply({part = bench.part}, text, {fresh = true})
      api.settle()
      if applied.refused then
        tested.passed = false
        tested.message = applied.message
        return
      end
      check_all(tested, linted, bench, dry)
      local fails = 0
      for _, r in ipairs(tested.results) do
        fails = fails + (r.passed and 0 or 1)
      end
      tested.passed = fails == 0
      tested.message = fails == 0 and ("%d checks pass"):format(#tested.results)
        or ("%d of %d checks fail"):format(fails, #tested.results)
    end
  ) as (boolean, string)
  for _, b in ipairs(benches) do
    pcall(api.part_remove, b.part)
    for _, file in ipairs(b.files) do
      pcall(api.fs_remove, file)
    end
  end
  pcall(api.fs_remove, dir .. "/dry")
  pcall(api.fs_remove, dir)
  if not ok then
    error(err, 0)
  end
  return tested
end

return Test
