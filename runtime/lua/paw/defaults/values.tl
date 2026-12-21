--- The default commands and keys: exact values. paw/defaults.tl loads it.
local api = paw.api
local util = paw.util
local command, map = paw.command, paw.keymap.set
local cursor = paw.cursor
local common = require("paw.defaults.common")
local need_part, read_pan, param_reader = common.need_part, common.read_pan, common.param_reader

command(
  "part.volume.set",
  function()
    local part = need_part()
    if not part then
      return
    end
    paw.ui.ask_value(
      {label = part.name .. " volume", now = part.volume, unit = "dB", min = -120, max = 24},
      function(v: number) part.volume = v; paw.notify(string.format("%s at %+.1f dB", part.name, part.volume)) end
    )
  end,
  {desc = "Type the part's volume in dB: a number (-6 is -6 dB), or +=2 and -=3 to step"}
)
command(
  "part.pan.set",
  function()
    local part = need_part()
    if not part then
      return
    end
    paw.ui.ask_value(
      {
        label = part.name .. " pan",
        now = util.round(part.pan * 100, 1),
        parse = read_pan,
        min = -100,
        max = 100,
        show = function(v: number): string return paw.draw.pan_text(v / 100) end,
      },
      function(v: number) part.pan = v / 100; paw.notify(part.name .. " panned " .. paw.draw.pan_text(part.pan)) end
    )
  end,
  {desc = "Type the part's pan: L30, R25, C, or -100 to 100; +=10 and -=10 step"}
)
command(
  "tempo.set",
  function()
    local point = paw.tempolane.point_at(cursor.beat)
    paw.ui.ask_value(
      {label = "Tempo", now = point.bpm, unit = "bpm", min = 1, max = 999},
      function(v: number)
        paw.tempolane.add(point.beat, v)
        paw.notify(
          string.format(
            "tempo %g bpm from %s", v, point.beat == 0 and "the start" or "bar " .. paw.time.bar_of(point.beat)
          )
        )
      end
    )
  end,
  {
    desc = "Type the tempo in force at the cursor (the change at or before it) in bpm: a number, or +=2 and -=3 to step",
    key = "grt",
    hint = "Type the tempo",
    label = "Set the tempo",
  }
)

command(
  "device.value",
  function()
    local device, row = common.inspector():selected()
    if not (device and row and row.param) then
      return paw.notify("choose a parameter in the devices view first", "warn")
    end
    local p = row.param
    local now = api.device_get(row.device.id).params[p.key]
    local unit = #p.choices == 0 and common.shown_unit(p, now) or nil
    paw.ui.ask_value(
      {
        label = p.name,
        now = now,
        unit = unit,
        min = p.min,
        max = p.max,
        parse = param_reader(row.device.id, p, unit),
        show = function(v: number): string return paw.params.format(p, v) end,
      },
      function(v: number)
        local inspector = common.inspector()
        local carried = inspector.members ~= nil
        local targets, gone = inspector.targets(row)
        local changed = 0
        for _, id in ipairs(inspector.members or {row.device.id}) do
          if targets[id][p.key] then
            api.device_set_param(id, p.key, v)
            changed = changed + 1
          end
        end
        local text = p.name .. " " .. paw.params.format(p, v)
        paw.notify(carried and inspector.say_changed(text, changed, gone) or text)
      end
    )
  end,
  {desc = "Type the value of the parameter chosen in the devices view, in its own unit"}
)

for _, name in ipairs({"arrange", "mixer"}) do
  map("grv", "part.volume.set", {view = name, desc = "Type the volume"})
  map("grp", "part.pan.set", {view = name, desc = "Type the pan"})
end
map("<leader>Tt", "tempo.tap", {desc = "Tap the tempo (the beat): again and again, in time", cannot_repeat = true})
