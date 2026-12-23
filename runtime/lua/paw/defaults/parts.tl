-- The default commands and keys: parts. Loaded by paw/defaults.tl;
-- like it, it uses nothing but the public `paw` module.
local type contracts = require("paw.contracts")
local type types = require("paw.types")
local type objects = require("paw.objects")
local type AudioModule = require("paw.audio")
local type LaneArmModule = require("paw.lane_arm")
local type FoldsModule = require("paw.folds")
local type FrontendModule = require("paw.frontend")
local type Context = paw.command.Context
local type Result = paw.command.Result
local api = paw.api
local messages = require("paw.messages")
local songmaster = require("paw.songmaster")
local part_names = require("paw.part_names")
local util = paw.util
local command = paw.command
local cursor = paw.cursor
local keymap = paw.keymap
local common = require("paw.defaults.common")
local need_part = common.need_part

--- One field of a part (`paw.api.part_get` with a key).
local part_name = api.part_get as function(id: integer, key: string): string
local part_output = api.part_get as function(id: integer, key: string): integer
local part_flag = api.part_get as function(id: integer, key: string): boolean

--- A choice of a list of parts: its id and its name.
local record Named
  id: integer
  name: string
end

--- The words of an argument, or nil when it is not there.
local function word(value: contracts.CommandArg): string
  return value ~= nil and tostring(value) or nil
end

--- The positional words of a command as one name: `send.remove Vox Plate`.
local function name_words(args: {contracts.CommandArg}): string
  local out: {string} = {}
  for i, value in ipairs(args) do
    out[i] = tostring(value)
  end
  return table.concat(out, " ")
end

--- Put a new part into the group that `o` or `O` next to part `beside`
--- puts it in (`paw.groups.home`): it then plays into that group.
local function join_group(part: integer, beside: integer, above: boolean)
  local group = beside and paw.groups.home(beside, above)
  if group then
    paw.groups.add(part, group)
  end
end

command.define(
  "part.add",
  function(ctx: Context): Result
    local index = cursor.index()
    local beside = index and cursor.part_id()
    local above = ctx.args.above as boolean
    -- A kind of part an extension defines: `part.add vocal`, `kind=vocal`.
    local kind = word(ctx.args.kind) or paw.part_kinds.kinds:get(word(ctx.args[1]) or "") and word(ctx.args[1])
    if kind then
      -- The kind's own words follow it (`part.add vocal Kitane`: a singer).
      local opts: {string: contracts.CommandArg} = {}
      local words: {string} = {}
      for k, v in pairs(ctx.args as {string | integer: contracts.CommandArg}) do
        if k is string and k ~= "kind" then
          opts[k] = v
        end
      end
      for i, given in ipairs(ctx.args) do
        if not (i == 1 and given == kind and not ctx.args.kind) then
          words[#words + 1] = given as string
        end
      end
      local args = opts as contracts.PartKindArgs
      args.words = words
      args.index = index and (above and index or index + 1) or nil
      local part = paw.part_kinds.add(kind, args)
      join_group(part.id, beside, above)
      cursor.set_part(part)
      return part as Result
    end
    local part = paw.add_part(
      {
        name = word(ctx.args.name) or word(ctx.args[1]),
        index = index and (above and index or index + 1) or nil,
      }
    )
    if ctx.args.device then
      -- Do not leave a part behind when its device cannot be added.
      local ok, err = pcall(part.add_device, part, tostring(ctx.args.device))
      if not ok then
        part:remove()
        error(err, 0)
      end
    end
    join_group(part.id, beside, above)
    cursor.set_part(part)
    return part as Result
  end,
  {
    desc = "Add a part below the cursor, or above it: `part.add Bass device=synth`, `part.add above=true`; a kind an extension defines: `part.add vocal`",
    key = "o",
    view = {"arrange", "mixer"},
    hint = "Add a part below",
    complete = function(): {string | contracts.CompleteCandidate}
      local out: {string | contracts.CompleteCandidate} = {}
      for _, spec in ipairs(paw.part_kinds.list()) do
        out[#out + 1] = {text = spec.name, desc = spec.title}
      end
      return out
    end,
  }
)
command(
  "part.new",
  function()
    local record Choice
      text: string
      kind: string
    end
    local items: {Choice} = {{text = "Part            an ordinary part"}}
    for _, spec in ipairs(paw.part_kinds.list()) do
      items[#items + 1] = {text = string.format("%-16s %s", spec.title, spec.desc or ""), kind = spec.name}
    end
    local spec: contracts.PickSource<Choice> = {
      title = "New part",
      items = items,
      format = function(item: Choice): string return item.text end,
      on_choose = function(item: Choice)
        local args = (item.kind and {kind = item.kind} or {}) as contracts.CommandArgs
        paw.cmd("part.add", args)
      end,
    }
    paw.pick(spec)
  end,
  {
    desc = "Add a part of a kind chosen from a list: an ordinary one, or one an extension defines (a vocal part, a drum part)",
  }
)
command(
  "part.kind",
  function(ctx: Context)
    local part = ctx.part
    local name = word(ctx.args[1])
    local was = paw.part_kinds.of(part.id)
    if not name then
      if not was then
        return paw.notify(part.name .. " has no kind")
      end
      paw.part_kinds.clear(part)
      return paw.notify(part.name .. " is an ordinary part again: its clips, lanes and devices stay")
    end
    if not paw.part_kinds.kinds:get(name) then
      return paw.notify("no kind of part `" .. name .. "`" .. paw.part_kinds.known_words(), "warn")
    end
    paw.part_kinds.set(part, name)
    paw.notify(
      part.name .. " is a " .. paw.part_kinds.kinds:get(name).title:lower() .. (was and " (was " .. was .. ")" or "")
    )
  end,
  {
    needs = {part = true},
    desc = "Change the kind of the part, keeping its clips, lanes and devices: `part.kind vocal`; `part.kind` alone makes it an ordinary part",
    complete = function(): {string | contracts.CompleteCandidate}
      local out: {string | contracts.CompleteCandidate} = {}
      for _, spec in ipairs(paw.part_kinds.list()) do
        out[#out + 1] = {text = spec.name, desc = spec.title}
      end
      return out
    end,
  }
)
command(
  "part.remove",
  function(ctx: Context)
    -- Never the cursor's part when another was meant.
    if ctx.args[1] ~= nil then
      error("part.remove removes the part at the cursor and takes no argument: `:t3 part.remove` removes part 3", 0)
    end
    local part = need_part()
    if not part then
      return
    end
    local index = cursor.index()
    part:remove()
    local list = paw.scope.parts()
    if #list > 0 then
      cursor.set_part(list[math.min(index, #list)])
    end
  end,
  {desc = "Remove the part"}
)
command(
  "part.rename",
  function(ctx: Context)
    local part = ctx.part
    if ctx.args[1] then
      part.name = tostring(ctx.args[1])
    else
      paw.ui.input(
        {prompt = "Part name: ", text = part.name},
        function(name: string)
          if name ~= "" then
            part.name = name
          end
        end
      )
    end
  end,
  {needs = {part = true}, desc = "Rename the part", key = "grn", view = {"arrange", "mixer"}}
)
-- The theme's part colours by name, for `part.color`.
local colour_names = require("paw.theme").hue_names
command(
  "part.color",
  function(ctx: Context)
    local part = ctx.part
    local want = ctx.args[1] and tostring(ctx.args[1]):lower()
    if not want then
      return paw.notify("part.color takes " .. table.concat(colour_names, ", ") .. ", a colour as #rrggbb, or none")
    end
    local hues = require("paw.theme").hues
    for i, name in ipairs(colour_names) do
      if name == want then
        want = hues[i]
      end
    end
    if want == "none" then
      part.color = nil
    elseif want:match("^#%x%x%x%x%x%x$") then
      part.color = want
    else
      paw.notify("no colour `" .. want .. "`: use " .. table.concat(colour_names, ", ") .. ", #rrggbb, or none", "warn")
    end
  end,
  {
    needs = {part = true},
    desc = "Give the part a colour: `part.color teal`, `part.color #ff8800`, `part.color none`",
    complete = function(): {string}
      local words = {"none"}
      for _, name in ipairs(colour_names) do
        words[#words + 1] = name
      end
      return words
    end,
  }
)
-- Where a part's sound goes: its output and its sends.

--- Choose among the parts a part can play into or send to.
local function pick_target(part: integer, title: string, with_master: boolean, on_choose: function(id: integer))
  local items: {FrontendModule.Target} = {}
  for _, target in ipairs(paw.frontend.routing(part).targets) do
    if with_master or target.id ~= paw.master.id then
      items[#items + 1] = target
    end
  end
  -- A send goes to a return first: a part with no instrument and no audio
  -- of its own, which is there to hold effects.
  if not with_master then
    local rank: {integer: integer} = {}
    for i, target in ipairs(items) do
      rank[target.id] = (paw.fx.preferred(target.id) == "instrument" and 0 or 1) * 1000 + i
    end
    table.sort(
      items, function(a: FrontendModule.Target, b: FrontendModule.Target): boolean return rank[a.id] < rank[b.id] end
    )
  end
  local spec: contracts.PickSource<FrontendModule.Target> = {
    title = title,
    items = items,
    format = function(t: FrontendModule.Target): string return t.name end,
    on_choose = function(t: FrontendModule.Target) on_choose(t.id) end,
  }
  paw.pick(spec)
end

command(
  "part.output",
  function(ctx: Context)
    local part = ctx.part
    local function set(target: integer)
      local ok, err = pcall(paw.frontend.act.set_output, part.id, target) as (boolean, string)
      if not ok then
        return paw.notify(messages.reason(tostring(err)), "warn")
      end
      paw.notify(part.name .. " → " .. paw.frontend.routing(part.id).output)
    end
    local name = word(ctx.args[1])
    if not name or name == "" then
      return pick_target(part.id, "Output of " .. part.name, true, set)
    end
    local target, err = part_names.find(name)
    if not target then
      return paw.notify(err, "warn")
    end
    set(target)
  end,
  {
    needs = {part = true},
    desc = "Play the part into another: `part.output Drum bus`, `part.output master`; alone, choose from a list",
    raw = true,
    complete = "parts",
  }
)

--- The parts a command for each part is about: those of a selection
--- of whole parts in the arrange view or of strips in the mixer, else the
--- cursor part.
local function selected_parts(): {integer}
  local selection = paw.selection.extent()
  if selection and (selection.view == "arrange" or selection.view == "mixer") then
    local rows: {integer} = paw.groups.rows()
    local out: {integer} = {}
    for row = math.floor(math.max(1, selection.r0)), math.floor(selection.r1) do
      if rows[row] then
        out[#out + 1] = rows[row]
      end
    end
    if #out > 0 then
      return out
    end
  end
  local id = cursor.part_id()
  return id and {id} or {}
end

command(
  "bus.new",
  function(ctx: Context)
    local name = ctx.args[1] and tostring(ctx.args[1]) or ""
    if name == "" then
      return paw.notify("name the bus: `bus.new Hall`", "warn")
    end
    local index = cursor.index()
    local part = paw.add_part({name = name, index = index and index + 1 or nil})
    api.node_set(part.id, {role = "bus"})
    cursor.set_part(part)
    paw.notify(string.format("added the bus %s: `:send %s` sends to it", name, name))
  end,
  {desc = "Add a part with a bus head below the cursor, for sends to play into: `bus.new Hall`", raw = true}
)

command(
  "send",
  function(ctx: Context)
    local ids = selected_parts()
    if #ids == 0 then
      return paw.notify("no part selected", "warn")
    end
    local words: {string} = {}
    for i, given in ipairs(ctx.args) do
      words[i] = tostring(given)
    end
    local target, taken, err: integer, integer, string
    if #words > 0 then
      target, taken, err = part_names.take(words)
      if not target then
        return paw.notify(err, "warn")
      elseif songmaster.is(target) then
        return paw.notify("a part sends to the master by its output: `:part.output master`", "warn")
      end
    end
    local level_word = words[(taken or 0) + 1]
    if level_word and not tonumber(level_word) or words[(taken or 0) + 2] then
      return paw.notify(
        string.format(
          "after the name of the part, `send` takes a level in dB: `send %s -9`", part_name(target, "name")
        ),
        "warn"
      )
    end
    local asked = tonumber(level_word) or tonumber(ctx.args.level)
    local level = asked or paw.opt.send_level
    local pre = ctx.args.pre ~= nil and ctx.args.pre ~= false and ctx.args.pre ~= 0 and ctx.args.pre ~= "0" or nil
    local function add(into: integer)
      local to = part_name(into, "name")
      local said: {string} = {}
      for _, id in ipairs(ids) do
        local name = part_name(id, "name")
        local index: integer
        for i, send in ipairs(api.part_get(id).sends) do
          if send.target == into then
            index = i
          end
        end
        local into_master = part_flag(into, "master")
        if id == into or into_master then
          said[#said + 1] = name .. " cannot send to " .. (into_master and "the master" or "itself")
        elseif index then
          -- The send is there: a level or `pre` given sets it; else it is as it was.
          local send = api.part_get(id).sends[index]
          local was = send.level
          local changed = (asked and math.abs(asked - was) > 1e-9)
            or (ctx.args.pre ~= nil and (send.pre or false) ~= (pre or false))
          if changed then
            paw.frontend.act.set_send(id, index, asked, ctx.args.pre ~= nil and (pre or false) or nil)
            local now = api.part_get(id).sends[index].level
            said[#said + 1] = string.format(
              "%s ↗ %s now at %g dB (was %g)%s", name, to, now, was, pre and ", ahead of the fader" or ""
            )
          else
            said[#said + 1] = string.format("%s already sends to %s at %g dB: unchanged", name, to, was)
          end
        else
          paw.frontend.act.add_send(id, into, level)
          if pre then
            paw.frontend.act.set_send(id, #api.part_get(id).sends, nil, true)
          end
          said[#said + 1] = string.format("%s ↗ %s at %g dB%s", name, to, level, pre and ", ahead of the fader" or "")
        end
      end
      if keymap.mode == "x" then
        keymap.set_mode("n")
      end
      paw.notify(#said == 1 and said[1] or string.format("%d parts: %s", #said, table.concat(said, "; ")))
    end
    if not target then
      local first = part_name(ids[1], "name")
      return pick_target(ids[1], "Send " .. (#ids == 1 and first or tostring(#ids) .. " parts") .. " to", false, add)
    end
    add(target)
  end,
  {
    desc = "Send the part's sound (or the selected parts') to another as well, at `send_level` dB unless told: `send Reverb -9`, `send Reverb -9 pre=1`; again with a level, set the send's level; alone, choose from a list",
    complete = {"parts"},
  }
)

command(
  "send.remove",
  function(ctx: Context)
    local part = ctx.part
    local sends = part:get().sends
    if #sends == 0 then
      return paw.notify("the part has no sends", "warn")
    end
    local index = 1
    if ctx.args[1] then
      local targets: {integer} = {}
      for i, send in ipairs(sends) do
        targets[i] = send.target
      end
      local target, why = part_names.among(name_words(ctx.args), targets, "send")
      if not target then
        return paw.notify(why, "warn")
      end
      for i, t in ipairs(targets) do
        if t == target then
          index = i
          break
        end
      end
    end
    local to = part_name(sends[index].target, "name")
    paw.frontend.act.remove_send(part.id, index)
    paw.notify(part.name .. " no longer sends to " .. to)
  end,
  {
    needs = {part = true},
    desc = "Take a send away: `send.remove Reverb`; alone, the first",
    complete = function(): {string}
      local part = cursor.part()
      local out: {string} = {}
      for _, send in ipairs(part and part:get().sends or {}) do
        out[#out + 1] = part_name(send.target, "name")
      end
      return out
    end,
  }
)

-- Groups of parts (see paw.groups).

--- The parts a group command is about: those of the selection, else the
--- cursor part.
local chosen_parts = common.chosen_parts

command(
  "part.group",
  function(ctx: Context)
    local parts = chosen_parts()
    if #parts == 0 then
      return paw.notify("no part to group", "warn")
    end
    -- Typed as a command alone, a raw command is given an empty text.
    local name = ctx.args[1] ~= "" and word(ctx.args[1]) or nil
    local function make(text: string)
      if not text or text == "" then
        return
      end
      local group = paw.groups.make(parts, text)
      if keymap.mode == "x" then
        keymap.set_mode("n")
      end
      cursor.set_part(group)
      paw.notify(
        string.format(
          "group “%s” holds %d part%s; its fader and devices act on all of them",
          text,
          #parts,
          #parts == 1 and "" or "s"
        )
      )
    end
    if name then
      return make(name)
    end
    paw.ui.input({prompt = "Group name: ", text = "Group"}, make)
  end,
  {
    desc = "Put the selected parts (or the cursor part) in a new group: `part.group Strings`",
    key = "<leader>tg",
    mode = {"n", "x"},
    view = "arrange",
    hint = "Group the selected parts",
    raw = true,
  }
)

--- Where the parts of folder `id` play: the part above it with a strip, or
--- the master.
local function folder_output(id: integer): string
  local out = part_output(id, "output")
  return out and part_name(out, "name") or "Master"
end

command(
  "group.sum",
  function(ctx: Context)
    local parts = chosen_parts()
    if #parts == 0 then
      return paw.notify("no part to put in a folder", "warn")
    end
    local name = ctx.args[1] ~= "" and word(ctx.args[1]) or nil
    local function make(text: string)
      if not text or text == "" then
        return
      end
      local folder = paw.groups.make(parts, text, true)
      if keymap.mode == "x" then
        keymap.set_mode("n")
      end
      cursor.set_part(folder)
      paw.notify(
        string.format(
          "folder “%s” holds %d %s straight into %s",
          text,
          #parts,
          #parts == 1 and "part; it plays" or "parts; they play",
          folder_output(folder.id)
        )
      )
    end
    if name then
      return make(name)
    end
    paw.ui.input({prompt = "Folder name: ", text = "Folder"}, make)
  end,
  {
    desc = "Put the selected parts (or the cursor part) in a new folder, a group with no strip of its own: `group.sum Drums`",
    raw = true,
  }
)

command(
  "group.bus",
  function()
    local part = need_part()
    if not part then
      return
    end
    local folder = paw.groups.is_folder(part.id) and part.id or paw.groups.of(part.id)
    if not folder or not paw.groups.is_folder(folder) then
      return paw.notify("not in a folder: `:group.bus` gives a folder a bus", "warn")
    end
    paw.groups.bus(folder)
    local n = #paw.groups.members(folder)
    paw.notify(
      string.format(
        "“%s” has a bus now; its fader and devices act on its %d part%s",
        part_name(folder, "name"),
        n,
        n == 1 and "" or "s"
      )
    )
  end,
  {desc = "Give the folder of the cursor a bus at 0 dB: it becomes a group whose fader and devices act on its parts"}
)

command(
  "part.ungroup",
  function(ctx: Context)
    local part = ctx.part
    if paw.groups.is_group(part.id) then
      paw.groups.dissolve(part.id)
      return paw.notify("the group is dissolved; its parts stay")
    end
    local out: {integer} = {}
    for _, id in ipairs(chosen_parts()) do
      if paw.groups.of(id) then
        paw.groups.remove(id)
        out[#out + 1] = id
      end
    end
    if #out == 0 then
      return paw.notify("“" .. part.name .. "” is in no group", "warn")
    end
    paw.notify(
      (#out == 1 and "“" .. part_name(out[1], "name") .. "” is" or #out .. " parts are") .. " out of the group"
    )
  end,
  {needs = {part = true}, desc = "Take the part out of its group; on a group, dissolve it"}
)

command(
  "part.into",
  function(ctx: Context)
    local parts = chosen_parts()
    local function into(group: integer)
      local moved: {integer} = {}
      for _, id in ipairs(parts) do
        if id ~= group then
          local ok, err = pcall(paw.groups.add, id, group) as (boolean, string)
          if not ok then
            return paw.notify(messages.reason(tostring(err)), "warn")
          end
          moved[#moved + 1] = id
        end
      end
      if #moved == 0 then
        return paw.notify("a group cannot go into itself", "warn")
      end
      local what = #moved == 1 and "“" .. part_name(moved[1], "name") .. "” is" or #moved .. " parts are"
      paw.notify(what .. " in the group “" .. part_name(group, "name") .. "”")
    end
    local groups: {Named} = {}
    for _, id in ipairs(api.part_list()) do
      if paw.groups.is_group(id) then
        groups[#groups + 1] = {id = id, name = part_name(id, "name")}
      end
    end
    local name = word(ctx.args[1])
    if name then
      local ids: {integer} = {}
      for i, group in ipairs(groups) do
        ids[i] = group.id
      end
      local group, why = part_names.among(name_words(ctx.args), ids, "group")
      if not group then
        return paw.notify(why, "warn")
      end
      return into(group)
    end
    if #groups == 0 then
      return paw.notify("no groups yet: `:part.group` makes one", "warn")
    end
    local spec: contracts.PickSource<Named> = {
      title = "Move into group",
      items = groups,
      format = function(g: Named): string return g.name end,
      on_choose = function(g: Named) into(g.id) end,
    }
    paw.pick(spec)
  end,
  {
    desc = "Move the part into a group: `part.into Strings`; alone, choose it from a list",
    raw = true,
    complete = function(): {string}
      local out: {string} = {}
      for _, id in ipairs(api.part_list()) do
        if paw.groups.is_group(id) then
          out[#out + 1] = part_name(id, "name")
        end
      end
      return out
    end,
  }
)

-- Folds (paw/folds.tl): view state of the window, never an undo step.
local function fold_words(f: FoldsModule.Fold): string
  return string.format("%s (%s)", paw.folds.name(f), paw.folds.describe(f))
end
local function fold_command(
  name: string, fn: function(): (FoldsModule.Fold, string), verb: function(f: FoldsModule.Fold): string, desc: string
)
  command(
    name,
    function()
      local f, why = fn()
      if not f then
        return paw.notify(why, "warn")
      end
      paw.notify(verb(f) .. " " .. fold_words(f))
    end,
    {desc = desc}
  )
end
--- `za` on a part with two or more clip lanes that is not a group: show
--- its lanes as rows, or fold them and go back to the part's row. False
--- when the part has fewer lanes.
local function toggle_lanes(id: integer): boolean
  if not id or songmaster.is(id) or paw.groups.is_group(id) then
    return false
  end
  local list = paw.lanes.clip_lanes(id)
  if #list < 2 then
    return false
  end
  local name = part_name(id, "name")
  if paw.lanes.is_open(id) then
    paw.lanes.open(id, false)
    cursor.set_part(id)
    paw.notify("folded the lanes of " .. name)
  else
    paw.lanes.open(id, true)
    paw.notify(string.format("%d lanes of %s: `j` goes down to one, `za` folds them", #list, name))
  end
  return true
end

command(
  "fold.toggle",
  function()
    if cursor.take() and paw.takes.fold_at_cursor() then
      return
    end
    local id = cursor.part_id()
    if cursor.source() and toggle_lanes(id) then
      return
    end
    if id and not songmaster.is(id) and not paw.groups.is_group(id) and paw.nest.toggle(id) then
      return
    end
    if not paw.folds.at() and paw.takes.fold_at_cursor() then
      return
    end
    if not paw.folds.at() and toggle_lanes(id) then
      return
    end
    local f, why = paw.folds.toggle()
    if not f then
      return paw.notify(why, "warn")
    end
    paw.notify((f.closed and "folded " or "opened ") .. fold_words(f))
  end,
  {
    desc = "Fold the fold at the cursor (a group, a fold of parts, a region), or open it; on a take lane, or a clip with takes in no fold, the take lanes; on a return row, its parts; on a part with two or more lanes, its lanes",
  }
)
fold_command("fold.close", paw.folds.close, function(): string return "folded" end, "Fold the fold at the cursor")
fold_command("fold.open", paw.folds.open, function(): string return "opened" end, "Open the fold at the cursor")
fold_command(
  "fold.delete",
  paw.folds.delete,
  function(): string return "deleted the fold" end,
  "Delete the fold at the cursor: its parts stay"
)
command(
  "fold.clear",
  function()
    local n = paw.folds.clear()
    paw.notify(string.format("deleted %d fold%s of this window", n, n == 1 and "" or "s"))
  end,
  {desc = "Delete every fold of this window: the parts stay"}
)
command(
  "fold.more",
  function(ctx: Context)
    local level = paw.folds.level(-(ctx.count or 1))
    paw.notify(
      level == 0 and "every region folded: `zr` opens a level" or ("regions open to level " .. tostring(level))
    )
  end,
  {desc = "Fold one more level of regions, the deepest first (as Vim's zm)"}
)
command(
  "fold.less",
  function(ctx: Context)
    local level = paw.folds.level(ctx.count or 1)
    paw.notify("regions open to level " .. tostring(level))
  end,
  {desc = "Open one more level of regions (as Vim's zr)"}
)
command(
  "fold.closeall",
  function() paw.folds.all(true); paw.notify("folded everything in this window: `zR` opens it all") end,
  {desc = "Fold every group and every fold of this window"}
)
command(
  "fold.openall",
  function() paw.folds.all(false); paw.notify("opened every fold of this window") end,
  {desc = "Open every group and every fold of this window"}
)

command(
  "group.link",
  function(ctx: Context)
    local part = ctx.part
    local group = paw.groups.is_group(part.id) and part.id or paw.groups.of(part.id)
    if not group then
      return paw.notify("not in a group", "warn")
    end
    paw.groups.link(group)
    paw.notify(
      string.format(
        "faders of “%s” %s",
        part_name(group, "name"),
        paw.groups.linked(group) and "are linked: moving one member's fader moves the others" or "are free again"
      )
    )
  end,
  {
    needs = {part = true},
    desc = "Link the faders of the group's members, or let them go: moving one moves the others by as many dB",
  }
)

-- VCAs: faders over parts that do not route them (see paw.vca).

local function vca_names(): {string}
  local out: {string} = {}
  for _, id in ipairs(paw.vca.list()) do
    out[#out + 1] = part_name(id, "name")
  end
  return out
end

--- Do something with a VCA: the one named, else one chosen from a list.
local function with_vca(given: contracts.CommandArg, title: string, from: {integer}, act: function(vca: integer))
  local name = word(given)
  if name == "" then
    name = nil
  end
  local vcas: {Named} = {}
  for _, id in ipairs(from) do
    vcas[#vcas + 1] = {id = id, name = part_name(id, "name")}
  end
  if name then
    local id, why = part_names.among(name, from, "VCA")
    if id then
      return act(id)
    end
    return paw.notify(why, "warn")
  end
  if #vcas == 0 then
    return paw.notify("no VCAs here: `:vca.make` makes one", "warn")
  end
  local spec: contracts.PickSource<Named> = {
    title = title,
    items = vcas,
    format = function(v: Named): string return v.name end,
    on_choose = function(v: Named) act(v.id) end,
  }
  paw.pick(spec)
end

command(
  "vca.make",
  function(ctx: Context)
    local parts = chosen_parts()
    if #parts == 0 then
      return paw.notify("no part to put under a VCA", "warn")
    end
    local function make(text: string)
      if not text or text == "" then
        return
      end
      local vca = paw.vca.make(parts, text)
      if keymap.mode == "x" then
        keymap.set_mode("n")
      end
      cursor.set_part(vca)
      paw.notify(
        string.format(
          "VCA “%s” moves %d part%s; their routing is as it was", text, #parts, #parts == 1 and "" or "s"
        )
      )
    end
    if ctx.args[1] and ctx.args[1] ~= "" then
      return make(tostring(ctx.args[1]))
    end
    paw.ui.input({prompt = "VCA name: ", text = "VCA"}, make)
  end,
  {
    desc = "A new VCA over the selected parts (or the cursor part): `vca.make Drums`",
    key = "<leader>tv",
    mode = {"n", "x"},
    view = "arrange",
    hint = "A new VCA over the selected parts",
    raw = true,
  }
)

command(
  "vca.assign",
  function(ctx: Context)
    local parts = chosen_parts()
    if #parts == 0 then
      return paw.notify("no part to put under a VCA", "warn")
    end
    with_vca(
      ctx.args[1],
      "Put under VCA",
      paw.vca.list(),
      function(vca: integer)
        for _, id in ipairs(parts) do
          local ok, err = pcall(paw.vca.assign, id, vca) as (boolean, string)
          if not ok then
            return paw.notify(messages.reason(tostring(err)), "warn")
          end
        end
      end
    )
  end,
  {
    desc = "Put the selected parts under a VCA: `vca.assign Drums`; alone, choose it from a list",
    key = "<leader>ta",
    mode = {"n", "x"},
    view = "arrange",
    hint = "Put the selected parts under a VCA",
    raw = true,
    complete = vca_names,
  }
)

command(
  "vca.release",
  function(ctx: Context)
    local parts = chosen_parts()
    local name = ctx.args[1]
    if not name or name == "" then
      for _, id in ipairs(parts) do
        paw.vca.unassign(id)
      end
      return
    end
    with_vca(
      name,
      "Take out of VCA",
      paw.vca.list(),
      function(vca: integer)
        for _, id in ipairs(parts) do
          paw.vca.unassign(id, vca)
        end
      end
    )
  end,
  {
    desc = "Take the selected parts out of a VCA (`vca.release Drums`), or out of all of them",
    key = "<leader>tr",
    mode = {"n", "x"},
    view = "arrange",
    hint = "Take the selected parts out of their VCAs",
    raw = true,
    complete = vca_names,
  }
)

command(
  "vca.dissolve",
  function(ctx: Context)
    local part = ctx.part
    if not paw.vca.is_vca(part.id) then
      return paw.notify("not a VCA", "warn")
    end
    paw.vca.dissolve(part.id)
    paw.notify("the VCA is gone; its parts stay, at their own faders")
  end,
  {needs = {part = true}, desc = "Take the VCA at the cursor away; its parts stay"}
)

command(
  "part.duplicate",
  function()
    local part = need_part()
    if part then
      cursor.set_part(part:duplicate())
    end
  end,
  {desc = "Duplicate the part"}
)

--- The clip lane row of the cursor in the arrange view, or nil: the keys
--- of a part act on that lane there (paw/lane_arm.tl).
local function lane_row(): integer
  if paw.ui.focused == "arrange" then
    return cursor.source()
  end
end

--- True, after a message, when `part` is a folder: it has no strip for
--- the keys of a strip.
local function folder_refuses(part: objects.Part, what: string): boolean
  if not paw.groups.is_folder(part.id) then
    return false
  end
  paw.notify(part.name .. " is a folder: it has no " .. what .. ", and `:group.bus` gives it a bus", "warn")
  return true
end

local on_lane: {string: function(part: integer, id: integer)} = {
  mute = paw.lane_arm.mute,
  solo = paw.lane_arm.solo,
  armed = paw.lane_arm.arm,
  monitor = paw.lane_arm.monitor,
}
local flag_words: {string: string} = {armed = "strip to record into", monitor = "strip to hear an input"}
--- The switch `flag` of a part, and to set it.
local function get_flag(part: objects.Part, flag: string): boolean
  if flag == "mute" then
    return part.mute
  end
  if flag == "solo" then
    return part.solo
  end
  if flag == "armed" then
    return part.armed
  end
  return part.monitor
end
local function set_flag(part: objects.Part, flag: string, on: boolean)
  if flag == "mute" then
    part.mute = on
  elseif flag == "solo" then
    part.solo = on
  elseif flag == "armed" then
    part.armed = on
  else
    part.monitor = on
  end
end
for _, flag in ipairs({"mute", "solo", "armed", "monitor"}) do
  command(
    "part." .. flag,
    function()
      local part = need_part()
      if not part then
        return
      end
      local lane = lane_row()
      if lane then
        return on_lane[flag](part.id, lane)
      end
      if paw.groups.is_folder(part.id) and (flag == "mute" or flag == "solo") then
        local said = paw.groups.switch(part.id, flag as paw.groups.Switch)
        return paw.notify(said or (part.name .. " holds no parts to " .. flag), said and "info" or "warn")
      end
      if folder_refuses(part, flag_words[flag]) then
        return
      end
      if flag == "armed" then
        return paw.lane_arm.arm_part(part.id)
      end
      set_flag(part, flag, not get_flag(part, flag))
    end,
    {desc = "Toggle " .. flag .. "; on a lane row, of the lane; on a folder, of its parts"}
  )
end

command(
  "lane.strip",
  function(ctx: Context)
    local part = ctx.part
    local lane = lane_row()
    if not lane then
      return paw.notify(
        "the cursor is not on a clip lane: `" .. paw.keymap.hint_key("<leader>aa") .. "` shows the lanes", "warn"
      )
    end
    local change = word(ctx.args[1]) or "on"
    if change ~= "on" and change ~= "off" and change ~= "toggle" then
      return paw.notify("lane.strip takes on, off or toggle, not " .. tostring(change), "warn")
    end
    paw.lane_arm.strip(part.id, lane, change as LaneArmModule.StripChange)
  end,
  {
    needs = {part = true},
    desc = "Give the clip lane at the cursor a strip of its own; `lane.strip off` plays it into the part again",
    complete = function(): {string} return {"on", "off", "toggle"} end,
  }
)

command(
  "part.volume",
  function(ctx: Context)
    local part = need_part()
    if not part or folder_refuses(part, "fader") then
      return
    end
    if ctx.args.by then
      common.change_parts({part.id}, "volume", tonumber(ctx.args.by) * (ctx.count or 1))
    elseif tonumber(ctx.args[1]) then
      common.change_parts({part.id}, "volume", nil, tonumber(ctx.args[1]))
    end
  end,
  {desc = "Set the volume in dB, or nudge it: `part.volume -6`, `part.volume by=1`"}
)
command(
  "part.pan",
  function(ctx: Context)
    local part = need_part()
    if not part or folder_refuses(part, "pan") then
      return
    end
    if ctx.args.by then
      common.change_parts({part.id}, "pan", tonumber(ctx.args.by) * (ctx.count or 1))
    elseif tonumber(ctx.args[1]) then
      common.change_parts({part.id}, "pan", nil, tonumber(ctx.args[1]))
    end
  end,
  {desc = "Set the pan from -1 to 1, or nudge it: `part.pan by=0.1`"}
)
--- Move the parts `ids` by `by` rows as one block, as far as the first or
--- the last row lets it.
local function move_block(ids: {integer}, by: integer)
  local index: {integer: integer} = {}
  local peers = paw.routes.peers(ids[1])
  for i, id in ipairs(peers) do
    index[id] = i
  end
  table.sort(ids, function(a: integer, b: integer): boolean return index[a] < index[b] end)
  local step = math.floor(util.clamp(by, 1 - index[ids[1]], #peers - index[ids[#ids]]))
  if step == 0 then
    return paw.notify(#ids .. " parts are at the " .. (by > 0 and "last" or "first") .. " row already", "warn")
  end
  for n = 1, #ids do
    local id = ids[step > 0 and #ids + 1 - n or n]
    api.part_move(id, index[id] + step)
  end
  paw.selection.shift(0, step)
  paw.notify(string.format("%d parts moved %s by %d", #ids, step > 0 and "down" or "up", math.abs(step)))
end
command(
  "part.move",
  function(ctx: Context)
    local part = need_part()
    if cursor.on_master() then
      return paw.notify("the master part stays after the last part", "warn")
    end
    if not part then
      return
    end
    local chosen = keymap.mode == "x" and chosen_parts() or {}
    if #chosen > 1 then
      return move_block(chosen, math.floor(tonumber(ctx.args.by) or 1) * (ctx.count or 1))
    end
    -- A count moves it that many places: `3<A-j>`.
    local from = cursor.index()
    local rows = #paw.routes.peers(part.id)
    local to = math.floor(util.clamp(from + (tonumber(ctx.args.by) or 1) * (ctx.count or 1), 1, rows))
    if to == from then
      return paw.notify(part.name .. " is on row " .. from .. " of " .. rows .. " already", "warn")
    end
    part:move(to)
    paw.notify(part.name .. " moved " .. (to > from and "down" or "up") .. " to row " .. to .. " of " .. rows)
  end,
  {desc = "Move the part, or the selected parts, down or up by the count: `part.move by=-1`"}
)
-- What each choice of input means, and the lists, are `paw.audio`'s; here
-- they are commands.
local function input_picker(part: objects.Part)
  paw.audio.pick(part)
end
--- The picker of the input of clip lane `id` of `part`.
local function lane_input_picker(part: objects.Part, id: integer)
  local lane: types.ClipLane
  for _, l in ipairs(paw.lanes.clip_lanes(part.id)) do
    if l.id == id then
      lane = l
    end
  end
  if not paw.lane_arm.records(lane) then
    return paw.notify(
      paw.lane_arm.label(part.id, lane) .. " holds " .. lane.kind .. " clips, which do not record", "warn"
    )
  end
  local spec: contracts.PickSource<LaneArmModule.Choice> = {
    title = "Input of " .. paw.lane_arm.label(part.id, lane),
    items = paw.lane_arm.choices(lane),
    format = function(item: LaneArmModule.Choice): string return (item.checked and "● " or "  ") .. item.label end,
    on_choose = function(item: LaneArmModule.Choice) paw.lane_arm.set_input(part.id, id, item.input) end,
  }
  paw.pick(spec)
end
command(
  "part.input",
  function(ctx: Context)
    local part = ctx.part
    local spec = ctx.args[1]
    local lane = lane_row()
    if lane and spec == nil then
      return lane_input_picker(part, lane)
    end
    if lane then
      return paw.lane_arm.set_input(part.id, lane, tostring(spec))
    end
    if spec == nil then
      return input_picker(part)
    end
    part.input = tostring(spec)
    paw.notify(paw.audio.owner(part, "audio") .. " ← " .. (paw.audio.label(part:get()) or "no audio input"))
  end,
  {
    needs = {part = true},
    desc = "Choose the part's input from a list; or set it: `part.input 1/2`, `part.input 3`, `part.input none`",
    key = "I",
    view = {"arrange", "mixer"},
    hint = "Choose the input",
    opens = true,
    complete = function(): {string}
      local words: {string} = {}
      local first = paw.parts()[1]
      for _, choice in ipairs(paw.audio.choices(cursor.part_id() or first and first.id or 0)) do
        if choice.group == "audio" then
          words[#words + 1] = choice.value.input
        end
      end
      if #words == 0 then
        words = {"none", "1", "2", "1/2"}
      end
      return words
    end,
  }
)
command(
  "part.midi",
  function(ctx: Context)
    local part = ctx.part
    local port = ctx.args[1] and name_words(ctx.args)
    if port == nil and ctx.args.ch == nil then
      return input_picker(part)
    end
    local value: AudioModule.InputValue = {}
    if port then
      -- A part of a port's name is enough.
      local found: string | boolean = port ~= "all" and port
      for _, p in ipairs(paw.midi.inputs()) do
        if found and p.name:lower():find((found as string):lower(), 1, true) then
          found = p.name
          break
        end
      end
      value.midi_port = found or false
    end
    if ctx.args.ch then
      local ch = tonumber(ctx.args.ch)
      value.midi_channel = ch and ch >= 1 and ch <= 16 and math.floor(ch) or false
    end
    paw.audio.choose(part, {value = value})
    paw.notify(paw.audio.owner(part, "midi") .. " ← " .. (paw.audio.label(part:get()) or "MIDI from every port"))
  end,
  {
    needs = {part = true},
    desc = "Take MIDI from one port and channel, or all: `part.midi Keystation ch=1`, `part.midi all`",
    complete = function(): {string}
      local words = {"all"}
      for _, p in ipairs(paw.midi.inputs()) do
        words[#words + 1] = p.name
      end
      return words
    end,
  }
)
command(
  "part.color.pick",
  function(ctx: Context)
    local part = ctx.part
    local hues = require("paw.theme").hues
    local record Hue
      name: string
      value: string
    end
    local items: {Hue} = {}
    for i, name in ipairs(colour_names) do
      items[#items + 1] = {name = name, value = hues[i]}
    end
    items[#items + 1] = {name = "none", value = nil}
    local spec: contracts.PickSource<Hue> = {
      title = "Colour of " .. part.name,
      items = items,
      format = function(item: Hue): string
        local now = (part.color or "") == (item.value or "") and "● " or "  "
        return now .. string.format("%-8s %s", item.name, item.value or "the theme's, in turn")
      end,
      on_choose = function(item: Hue)
        api.undo_label("color of " .. part.name)
        part.color = item.value
        paw.notify(part.name .. " is " .. item.name)
      end,
    }
    paw.pick(spec)
  end,
  {needs = {part = true}, desc = "Choose the part's colour from the theme's hues"}
)
