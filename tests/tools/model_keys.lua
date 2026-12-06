--- A model-based test of the keys of an editor, from a fixed seed. A test
--- file loads it with `dofile("tests/tools/model_keys.lua")(T)` and calls the
--- function that it gives with a spec:
---
---   what     the name of the editor, for the messages
---   seed     the seed of the keys (a whole number)
---   count    how many keys to type, 200 if not given
---   open     a function that makes the fixture and opens the editor
---   state    a function that gives the project as text, with no cursor
---   motions  the keys that only move
---   changes  the keys that change the project
---
--- The rules of each key: a motion keeps the state. A change that changes
--- the state is one undo step: `u` gives back the state before it exactly,
--- and `<C-r>` the state after it. At least one key must change the
--- project. A failure, or an error of a key, names the seed and every key
--- typed until then.

--- A linear congruential generator: the same numbers for the same seed.
local function generator(seed)
  local state = seed % 2147483647
  if state <= 0 then state = state + 2147483646 end
  return function(n)
    state = (state * 16807) % 2147483647
    return 1 + state % n
  end
end

return function(T)
  return function(spec)
    local random = generator(spec.seed)
    spec.open()
    local typed = {}
    local function fail(rule, want, got)
      error(
        string.format(
          "%s, seed %d: %s\nkeys: %s\nwant:\n%s\ngot:\n%s",
          spec.what,
          spec.seed,
          rule,
          table.concat(typed, " "),
          want,
          got
        ),
        3
      )
    end
    local function press(key)
      local ok, err = pcall(T.keys, key)
      if not ok then fail("the keys raise an error: " .. tostring(err), "", "") end
    end
    local kinds = { { list = spec.motions, motion = true }, { list = spec.changes, motion = false } }
    local changed = 0
    for _ = 1, spec.count or 200 do
      local kind = kinds[random(2)]
      local key = kind.list[random(#kind.list)]
      typed[#typed + 1] = key
      local before = spec.state()
      press(key)
      local after = spec.state()
      if kind.motion then
        if after ~= before then fail(key .. " is a motion and keeps the project", before, after) end
      elseif after ~= before then
        changed = changed + 1
        press("u")
        local undone = spec.state()
        if undone ~= before then fail("one u after " .. key .. " gives the project back", before, undone) end
        press("<C-r>")
        local redone = spec.state()
        if redone ~= after then fail("<C-r> after u does " .. key .. " again", after, redone) end
      end
    end
    if changed == 0 then fail("no key changed the project, so no undo was checked", "", "") end
  end
end
