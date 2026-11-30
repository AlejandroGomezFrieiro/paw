local api = require("paw.api")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local producers = require("paw.producers")
local takes = require("paw.takes")
local lanes = require("paw.lanes")

--- `paw.lane_derive`: the derived lanes of a part. A store wire of a
--- producer node (`#p1 => "Voicing"` in the text of a part graph) feeds a
--- derived lane. The module finds the store wire of a lane and runs it (a
--- derive or a re-derive adds a derived take to each clip of the lane). It
--- renders a derived take or a lane into source takes, cuts the provenance
--- of a lane, and says how fresh a lane is for its head and for `K`.
--- Nothing runs by itself: only a derive or a render starts a producer.
local record M
  --- The store wire that feeds a lane: the producer node, its kind, its
  --- values and seed, the lanes that it reads, in order, and the lane that
  --- keeps its result.
  record Wire
    part: integer
    node: integer
    producer: string
    params: types.Meta
    seed: integer
    reads: {integer}
    lane: integer
  end

  --- How fresh a lane is, as the piece `bake` of a head shows it:
  --- `fresh`, `stale` (a source changed, or nothing is derived yet),
  --- `progress` while a job runs, `absent` when the producer is not
  --- defined. Nil for a lane that is not derived.
  enum Bake
    "fresh"
    "stale"
    "progress"
    "absent"
  end
end

--- The jobs that run now, by the id of the lane that they feed.
local running: {integer: producers.Job} = {}

local function part_graph(part: integer): types.PartGraph
  local ok, p = pcall(api.part_get, part)
  return ok and p.graph or nil
end

--- The clip lane `lane` of part `part`, or nil.
local function lane_of(part: integer, lane: integer): types.ClipLane
  for _, l in ipairs(lanes.clip_lanes(part)) do
    if l.id == lane then
      return l
    end
  end
end

--- The part that holds the clip lane `lane`, or nil.
function M.part_of(lane: integer): integer
  for _, id in ipairs(api.part_list()) do
    if lane_of(id, lane) then
      return id
    end
  end
end

--- The store wire that feeds lane `lane` of part `part`, or nil.
function M.wire(part: integer, lane: integer): M.Wire
  local graph = part_graph(part)
  if not graph then
    return nil
  end
  local node: integer
  for _, w in ipairs(graph.wires) do
    if w.store and w.to.lane == lane then
      node = w.from.node
    end
  end
  if not node then
    return nil
  end
  local wire: M.Wire = {part = part, node = node, reads = {}, lane = lane}
  for _, n in ipairs(graph.nodes) do
    if n.id == node then
      wire.producer, wire.params, wire.seed = n.producer, n.params, n.seed
    end
  end
  for _, w in ipairs(graph.wires) do
    if not w.store and w.to.node == node and w.from.lane then
      wire.reads[#wire.reads + 1] = w.from.lane
    end
  end
  return wire
end

--- The clips of part `part` on lane `lane`, in the order of their starts.
function M.clips(part: integer, lane: integer): {types.Clip}
  local l = lane_of(part, lane)
  if not l then
    return {}
  end
  local on: {integer: boolean} = {}
  for _, take in ipairs(l.takes) do
    on[take.id] = true
  end
  local out: {types.Clip} = {}
  for _, c in ipairs(api.clip_list(part)) do
    if on[c.take] and not c.cue then
      out[#out + 1] = c
    end
  end
  table.sort(out, function(a: types.Clip, b: types.Clip): boolean return a.start < b.start end)
  return out
end

--- Whether lane `lane` of part `part` is derived: a store wire feeds it,
--- or a clip on it plays a derived take.
function M.is_derived(part: integer, lane: integer): boolean
  if M.wire(part, lane) then
    return true
  end
  for _, c in ipairs(M.clips(part, lane)) do
    if takes.provenance(c) then
      return true
    end
  end
  return false
end

local RANK: {M.Bake: integer} = {fresh = 1, stale = 2, absent = 3}

--- How fresh lane `lane` of part `part` is, and the share of the job that
--- is done while it runs (0 to 1). Nil for a lane that is not derived.
function M.bake(part: integer, lane: integer): M.Bake, number
  local job = running[lane]
  if job and not job.done then
    return "progress", job.progress or 0
  end
  local wire = M.wire(part, lane)
  local worst: M.Bake
  local any = false
  for _, c in ipairs(M.clips(part, lane)) do
    local now = takes.freshness(c) as M.Bake
    if now then
      any = true
      if not worst or RANK[now] > RANK[worst] then
        worst = now
      end
    end
  end
  if wire and not producers.get(wire.producer) then
    return "absent"
  elseif wire and not any then
    return "stale"
  end
  return worst
end

--- The names of the lanes that a derived lane reads, from its store wire
--- or else from the provenance of its clips.
function M.sources(part: integer, lane: integer): {string}
  local names: {string} = {}
  local wire = M.wire(part, lane)
  for _, id in ipairs(wire and wire.reads or {}) do
    local l = lane_of(part, id)
    names[#names + 1] = l and l.name or tostring(id)
  end
  return names
end

--- The name of lane `lane` of part `part`.
function M.name(part: integer, lane: integer): string
  local l = lane_of(part, lane)
  return l and l.name or tostring(lane)
end

--- The clips of `reads` (other than the first) that overlap clip `c`.
local function overlaps(part: integer, reads: {integer}, c: types.Clip): {integer}
  local out: {integer} = {c.id}
  for i = 2, #reads do
    for _, other in ipairs(M.clips(part, reads[i])) do
      if other.start < c.start + c.length and other.start + other.length > c.start then
        out[#out + 1] = other.id
      end
    end
  end
  return out
end

--- The clip of lane `lane` that a producer made from clip `input`, by the
--- first input of the provenance of one of its takes.
local function made_from(part: integer, lane: integer, input: integer): types.Clip
  for _, c in ipairs(M.clips(part, lane)) do
    for _, entry in ipairs(c.takes and c.takes.list or {}) do
      local made = entry.provenance or entry.rendered
      if made and made.inputs and made.inputs[1] == input then
        return c
      end
    end
  end
end

--- One input of a run of a store wire: the clips that the producer reads
--- for one clip of its first lane, and where its output goes.
local record Piece
  input: types.Clip
  inputs: {integer}
  target: types.Clip
  made: types.TakeProvenance
  output: types.TakeContent
end

--- Put the output of `piece` on lane `lane` as a derived take that plays.
local function keep(part: integer, lane: integer, piece: Piece)
  local target = piece.target and api.clip_get(piece.target.id)
  local name = string.format("%s %s", piece.made.producer, piece.input.name ~= "" and piece.input.name or "take")
  local list: {types.TakeData} = {}
  if target then
    local now = takes.of(target)
    if now then
      for i, entry in ipairs(now.list) do
        list[i] = {name = entry.name, provenance = entry.provenance, rendered = entry.rendered, from = i}
      end
    else
      list[1] = {name = target.name, from = 1}
    end
  else
    local id = api.clip_add(
      part, {lane = lane, start = piece.input.start, length = piece.input.length, name = piece.input.name}
    )
    target = api.clip_get(id)
  end
  piece.output.kind = piece.output.kind or target.kind
  list[#list + 1] = {name = string.format("%s %d", name, #list + 1), provenance = piece.made, content = piece.output}
  api.clip_takes_set(target.id, {active = #list, list = list})
end

--- Run the store wire of lane `lane` of part `part`: the producer makes a
--- derived take for each clip of the first lane that it reads, from that
--- clip and the clips of its other lanes that overlap it. Each derived
--- take goes on the clip of the lane that the producer made from the same
--- clip before (a re-derive keeps the old takes), or on a new clip of the
--- lane. All of it is one job, and one undo step when the job ends, with
--- `after` when it is given. Gives the job and the number of clips.
function M.derive(part: integer, lane: integer, after?: function()): producers.Job, integer
  local wire = M.wire(part, lane)
  if not wire then
    error(string.format("the lane %s has no store wire: no producer feeds it", M.name(part, lane)), 0)
  end
  local spec = producers.get(wire.producer)
  if not spec then
    error(string.format("the producer %s is not defined: the lane keeps what it holds", wire.producer), 0)
  elseif #wire.reads == 0 then
    error(string.format("the producer %s reads no lane: wire a lane into it", wire.producer), 0)
  end
  local pieces: {Piece} = {}
  for _, c in ipairs(M.clips(part, wire.reads[1])) do
    local inputs = overlaps(part, wire.reads, c)
    pieces[#pieces + 1] = {
      input = c,
      inputs = inputs,
      target = made_from(part, lane, c.id),
      made = {
        producer = wire.producer,
        version = spec.version,
        params = wire.params,
        inputs = inputs,
        source = api.clips_hash(inputs),
        seed = wire.seed,
      },
    }
  end
  if #pieces == 0 then
    error(string.format("the lane %s has no clip: the producer has nothing to read", M.name(part, wire.reads[1])), 0)
  end
  local run: contracts.ProducerRun = {inputs = {}, params = wire.params or {}, seed = wire.seed}
  local job = producers.start(
    wire.producer,
    run,
    function()
      for _, piece in ipairs(pieces) do
        keep(part, lane, piece)
      end
      if after then
        after()
      end
    end,
    function(r: contracts.ProducerRun): types.TakeContent
      for i, piece in ipairs(pieces) do
        local contents: {types.TakeContent} = {}
        for k, id in ipairs(piece.inputs) do
          contents[k] = takes.content(id, nil)
        end
        r.inputs, r.input = contents, contents[1]
        piece.output = spec.run(r)
        r:progress(i / #pieces)
      end
      return {}
    end
  )
  running[lane] = job
  return job, #pieces
end

--- Make a source take of the derived take that clip `id` plays: a copy
--- that plays and can be edited, and that keeps where it came from. The
--- derived take stays. One undo step. Gives the number of the new take.
function M.render_clip(id: integer): integer
  local c = api.clip_get(id)
  local made = takes.provenance(c)
  if not made then
    error("the clip plays a source take: only a derived take is rendered", 0)
  end
  local t = takes.of(c)
  local entry = t.list[t.active]
  return api.clip_take_render(id, (entry.name or ("take " .. t.active)) .. " render")
end

--- Render each clip of lane `lane` that plays a derived take. Gives the
--- number of clips.
function M.render_lane(part: integer, lane: integer): integer
  local n = 0
  for _, c in ipairs(M.clips(part, lane)) do
    if takes.provenance(c) then
      M.render_clip(c.id)
      n = n + 1
    end
  end
  return n
end

--- Add a store wire from the producer node `node` (`p1`) of part `part`
--- into a new lane named `name`, through the text of the part graph. One
--- undo step. Gives the id of the new lane.
function M.store_into(part: integer, node: string, name: string): integer
  local before: {integer: boolean} = {}
  for _, l in ipairs(lanes.clip_lanes(part)) do
    before[l.id] = true
  end
  local text = api.part_graph_text(part) .. string.format("#%s => %q\n", node, name)
  local applied = api.part_graph_apply(part, text)
  if applied.refused then
    error(applied.message, 0)
  end
  for _, l in ipairs(lanes.clip_lanes(part)) do
    if not before[l.id] then
      return l.id
    end
  end
  error(string.format("#%s keeps its result in a lane already: render that lane", node), 0)
end

--- Cut the provenance of lane `lane`: its store wire goes, and the takes of
--- its clips become source takes. One undo step. Gives what was cut.
function M.detach(lane: integer): types.LaneDetached
  running[lane] = nil
  return api.lane_detach(lane)
end

local BAKE_TEXT: {M.Bake: string} = {
  fresh = "fresh: what its producer makes now",
  stale = "stale: a source changed, or nothing is derived yet; :lane.derive makes it again",
  progress = "a job of its producer runs",
  absent = "its producer is not defined: the lane keeps and plays what it holds",
}

--- What `K` says more of a derived lane: the producer that feeds it, the
--- lanes that it reads, how fresh it is, and the commands of a derived lane.
lanes.derived_lines = function(part: integer, lane: types.ClipLane): {string}
  local state = M.bake(part, lane.id)
  if not state then
    return {}
  end
  local out: {string} = {}
  local wire = M.wire(part, lane.id)
  if wire then
    local from = M.sources(part, lane.id)
    out[1] = string.format(
      "  derived by %s from %s", wire.producer, #from > 0 and table.concat(from, ", ") or "no lane"
    )
  else
    out[1] = "  derived takes, with no producer that feeds the lane"
  end
  out[#out + 1] = "  bake    " .. BAKE_TEXT[state]
  out[#out + 1] = "  :lane.render makes source takes, :lane.detach cuts the provenance"
  return out
end

return M
