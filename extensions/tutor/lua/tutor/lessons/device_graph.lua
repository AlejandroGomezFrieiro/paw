-- Lesson 18: splits in the devices view, a layer for parallel compression.
local function view() return paw.ui.views:get("devices") end

--- The first split of the chain of the part `name`, or nil.
local function first_split(name)
  local part = paw.part(name)
  local chain = part and paw.chain.get({ part = part.id })
  for _, node in ipairs(chain and chain.root.branches[1].nodes or {}) do
    if node.split then return node.split end
  end
end

return {
  id = "device-graph",
  title = "Splits and parallel compression",
  intro = [[
In this lesson, we compress a drum part in parallel. We keep the dry
sound and add a copy of it that a compressor squeezes hard.

The chain of a part is a row of devices. A split is a device that sends the
sound into two or more branches and adds them again at its end, so a chain
can have a tree. A layer split gives each branch the whole sound. In the
practice project, the drums have only the kit. We add a compressor, wrap it
in a layer, and set the level of its branch.]],
  idea = [[
In the devices view, `h` `l` `j` `k` move from node to node. An operator such
as `gs` takes a motion or a text object (`in` is the node under the cursor),
and then it waits for the letter of the kind of split: `l` is a layer and
`b` is a band. `\s` solos the branch under the cursor, and `+` `-` change its
gain. Each change is one undo step.]],
  vim = [[
The keys of the devices view work on nodes as the keys of Vim work on text.
`d`, `y`, `p` and `gc` are the operators that you know, and `in` is a text
object, as `iw` is.]],
  setup = function(look)
    paw.project.tempo = 100
    local drums = paw.add_part({ name = "Drums", volume = -4 })
    drums:add_device("drums")
    drums:add_clip({ name = "beat", start = 0, length = 8, notes = look.drums(look.beat, 2) })
    paw.transport.loop_start, paw.transport.loop_end, paw.transport.loop_enabled = 0, 8, true
  end,
  at = function() paw.cursor.set_part(paw.part("Drums")) end,
  steps = {
    {
      say = "Press `<leader>dd` to show the devices of the drums. Then press `<C-w>k` to go up from the inspector to the devices view.",
      keys = { "<leader>dd", "<C-w>k" },
      check = function(ctx, look)
        if look.focused() == "inspector" then ctx.in_inspector = true end
        return ctx.in_inspector == true and look.focused() == "devices"
      end,
      done = "The devices view shows the drum kit as a card, and it has the keys.",
    },
    {
      say = "`a` adds a device after the node under the cursor. Press `a`, type `compressor` and press `<CR>`.",
      keys = { "a", "compressor", "<CR>" },
      check = function(_, look) return look.device("Drums", "compressor") ~= nil end,
      done = "The compressor is in the chain, after the kit.",
    },
    {
      say = "Press `l` to go to the compressor.",
      keys = { "l" },
      check = function(_, look)
        local at = view().cursor
        return at ~= nil and look.device("Drums", "compressor") ~= nil and look.device("Drums", "compressor").id == at
      end,
      done = "The compressor is under the cursor.",
      hint = "`h` goes back to the kit.",
    },
    {
      say = "`gs` wraps nodes in a split. `in` names the node under the cursor, and `l` is the letter of a layer. Press `gsin` and then `l`.",
      keys = { "gsin", "l" },
      check = function()
        local split = first_split("Drums")
        return split ~= nil and split.kind == "layer"
      end,
      done = "The compressor is in the first branch of a layer, and the second branch is empty, so it passes the dry sound.",
      hint = "If the message asks for a kind of split, press `l`.",
    },
    {
      say = "`zo` opens the split, and `l` goes to its first branch. Press `zo`, then `l`.",
      keys = { "zo", "l" },
      check = function()
        local at = view().cursor
        local split = first_split("Drums")
        return split ~= nil and at == split.branches[1].id
      end,
      done = "The title says that the cursor is on branch 1.",
    },
    {
      say = "`-` lowers the gain of a branch, and a count gives the step. Press `12-` to make the compressed copy 12 dB lower than the dry sound.",
      keys = { "12-" },
      check = function()
        local split = first_split("Drums")
        return split ~= nil and split.branches[1].gain == -12
      end,
      done = "The first branch is at -12 dB. The second branch is still at 0 dB.",
    },
    {
      say = "`\\s` plays the branch under the cursor alone. Press `\\s` to hear only the compressed copy, and press `\\s` again to hear both.",
      keys = { "\\s", "\\s" },
      start = function(ctx)
        ctx.solo = false
      end,
      check = function(ctx)
        local split = first_split("Drums")
        if split and split.branches[1].solo then ctx.solo = true end
        return ctx.solo and split ~= nil and not split.branches[1].solo
      end,
      done = "The title said SOLO while the branch played alone.",
    },
    {
      say = "Listen to the drums. Press `<leader><Space>`, and `<leader><Space>` to stop.",
      keys = { "<leader><Space>", { advance = 300 }, "<leader><Space>" },
      check = function(ctx, look) return look.played(ctx) end,
      done = "You hear the dry kit and a copy under it.",
    },
    {
      say = "`u` undoes the last change, and each change is one step. Press `u` three times to take back the solo, the end of the solo and the gain of the branch.",
      keys = { "u", "u", "u" },
      check = function()
        local split = first_split("Drums")
        return split ~= nil and (split.branches[1].gain or 0) == 0
      end,
      done = "The branch is at 0 dB again.",
      hint = "Each of `\\s`, `\\s` and `12-` is one step.",
    },
    {
      say = "paw has racks, which are chains of devices that someone made for you. Press `a`, type `parallel crush` and read the preview at the right, and then press `<Esc>`.",
      keys = { "a", "parallel crush", "<Esc>" },
      check = function(ctx)
        if paw.pick.state() then ctx.seen = true end
        return ctx.seen == true and paw.pick.state() == nil
      end,
      done = "The preview lists what the rack adds. It is the same layer that we made, with an EQ and a saturation.",
    },
  },
  outro = "We compressed a drum part in parallel with a layer split, and we set the level and the solo of a branch. We saw that each step is one undo, and that paw has racks that make the same chain.",
}
