local T = ...
local test, eq = T.test, T.eq
local pick = paw.pick

local GREEK = { "alpha", "beta", "gamma", "delta", "epsilon" }

--- A picker over GREEK that `<F9>` opens, as a key of the person opens
--- one, and the calls into its source and its choice.
local function greek_on_f9(extra)
  T.start({ parts = { { name = "A" } } })
  local calls = { source = 0, chosen = {} }
  local function counted(fn)
    return function(...)
      calls.source = calls.source + 1
      return fn(...)
    end
  end
  local function identity(item) return item end
  paw.keymap.set("<F9>", function()
    local spec = {
      title = "Greek",
      items = counted(function() return GREEK end),
      format = counted(identity),
      primary = counted(identity),
      search = counted(identity),
      boost = counted(function() return 0 end),
      on_choose = function(item) calls.chosen[#calls.chosen + 1] = item end,
    }
    for k, v in pairs(extra or {}) do
      spec[k] = v
    end
    pick(spec)
  end)
  T.after(function() paw.keymap.del("<F9>") end)
  T.input("<F9>")
  eq(pick.state() and pick.state().title, "Greek", "F9 opened the picker")
  return calls
end

test("letters typed in an open picker call no key of Lua and no source, and Enter chooses once", function()
  local calls = greek_on_f9()
  local asked = calls.source
  local typed = T.input("elt")
  eq(typed.key, 0, "the kernel read the three letters")
  eq(calls.source, asked, "the source was not asked again")
  eq({ pick.state().query, pick.state().matches }, { "elt", { "delta" } }, "the query and its match")
  local enter = T.input("<CR>")
  eq({ enter.key, calls.chosen }, { 1, { "delta" } }, "Enter went to Lua and chose delta once")
  eq(pick.state(), nil, "Enter closed the picker")
end)

test("a listener of key.pre hears each key typed in a picker, and the query still narrows", function()
  greek_on_f9()
  local heard = 0
  local handle = paw.on("key.pre", function() heard = heard + 1 end)
  T.after(function() paw.off(handle) end)
  eq(T.input("ga").key, 2, "each key went to Lua")
  eq({ heard, pick.state().matches }, { 2, { "gamma" } }, "the listener heard both, and ga matches gamma")
end)

test("a move in a picker that hears its items gives Lua the move once, and no key", function()
  local heard = {}
  greek_on_f9({ audition = function(item) heard[#heard + 1] = item end })
  local moved = T.input("<C-n>")
  eq({ moved.key, moved.pick_moved }, { 0, 1 }, "the kernel read the key and told Lua of the move")
  T.advance_until(function() return #heard > 0 end, "the item under the selection is heard", 1000)
  eq(heard[#heard], "beta", "the picker hears the item that the selection went to")
end)

test("an action of a picker on a key that marks runs in Lua on the item selected", function()
  local ran = {}
  greek_on_f9({ actions = { ["<C-a>"] = function(item) ran[#ran + 1] = item end } })
  local pressed = T.input("<C-a>")
  eq({ pressed.key, ran }, { 1, { "alpha" } }, "Ctrl-a went to Lua and ran the action on alpha")
end)
