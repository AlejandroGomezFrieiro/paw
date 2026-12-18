-- The project's sound files: listing what is missing, relinking it, and
-- copying files from elsewhere into the project's own `media` folder.
-- The work is in the kernel (crates/paw-core/src/session/media.rs).
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local messages = require("paw.messages")
local command = require("paw.command")
local events = require("paw.events")
local kernel = require("paw.events.kernel")
local options = require("paw.options")
local util = require("paw.util")
local type types = require("paw.types")
local type objects = require("paw.objects")
local pack = require("paw.pack")

--- A clip: its id, or the clip (`paw.clip`, `paw.cursor.clip`).
local type ClipRef = integer | objects.Clip

local type Context = command.Context
local type Result = command.Result

local record M
  type ClipRef = ClipRef
  --- A portable copy of the project (`:pack`).
  pack: pack
end

M.pack = pack

options.define("copy_imports", false) -- importing copies the file into `media` beside the project

-- Long files are played from the disk, not held in memory: see the
-- options `media_stream` and `media_cache`.
api.media_store(tonumber(options.opt.media_stream) or 0, tonumber(options.opt.media_cache) or 16)
events.on(
  options.changed,
  function(e: options.Changed)
    if e.name == "media_stream" then
      api.media_store(tonumber(e.value) or 0)
    end
  end,
  {names = {"media_stream"}}
)

local function name_of(path: string): string
  return tostring(path):match("([^/]+)$") or tostring(path)
end

--- Files the project's clips play that are not there, once each.
function M.missing(): {string}
  return api.media_missing()
end

--- Every file the project plays: `{ path, missing, inside, on_disk, hash,
--- size }`. `hash` (`b3:` and 64 hexadecimal digits, the BLAKE3 hash of the
--- file's bytes) and `size` are nil until paw has read the file.
function M.list(): {types.MediaFile}
  return api.media_list()
end

--- Make the clips that play `from` play the file `to`, and find the other
--- files that paw cannot find in the folder of `to`. One undo step. Returns
--- `{ clips, found, missing }`. A file with other sound than `from` had is
--- refused, unless `anyway`.
function M.relink(from: string, to: string, anyway?: boolean): types.MediaFound
  return api.media_relink(from, to, anyway)
end

--- Find in a directory tree each file that paw cannot find. One undo step.
--- Returns `{ found, missing }`.
function M.search(dir: string): types.MediaFound
  return api.media_search(dir)
end

--- Copy every file from outside the project's folder into `media` beside
--- it and point the clips at the copies. A file with the same bytes as one
--- the folder has already is not copied again. One undo step. Returns
--- `{ copied, same, missing, dir }`.
function M.collect(): types.MediaCollected
  return api.media_collect()
end

local function still(result: types.MediaFound): string
  local n = #(result.missing or {})
  return n == 0 and "nothing is missing now" or string.format("%d still missing", n)
end

--- Relink `from` to `to`, then `done` with the result. When `to` holds
--- other sound than `from` had, ask first.
local function relink_asking(from: string, to: string, done: function(result: types.MediaFound))
  local ok, result = pcall(api.media_relink, from, to)
  if ok then
    return done(result as types.MediaFound)
  end
  local message = tostring(result)
  if not message:find("other sound", 1, true) then
    return paw.notify(message, "error")
  end
  local use = "Use it: its clips play the other sound"
  paw.pick.open(
    {
      title = message,
      items = {use, "Cancel"},
      format = function(item: string): string return item end,
      on_choose = function(item: string)
        if item == use then
          done(api.media_relink(from, to, true))
        end
      end,
    }
  )
end

--- An entry of the list of `M.relink_pick`.
local record Missing
  label: string
  search: boolean
  path: string
end

--- Select a file for a file that paw cannot find, or a directory where paw finds all of them.
function M.relink_pick()
  local missing = api.media_missing()
  if #missing == 0 then
    return paw.notify("no media is missing")
  end
  local items: {Missing} = {{label = "Search a directory for all of them…", search = true}}
  for _, path in ipairs(missing) do
    items[#items + 1] = {label = name_of(path) .. "  " .. path, path = path}
  end
  paw.pick.open(
    {
      title = string.format("Missing media (%d)", #missing),
      items = items,
      format = function(item: Missing): string return item.label end,
      on_choose = function(item: Missing)
        if item.search then
          return paw.pick.file(
            {
              title = "Search for missing media",
              directory = true,
              on_choose = function(dir: string)
                local result = api.media_search(dir)
                paw.notify(
                  string.format("found %d file%s; %s", result.found, result.found == 1 and "" or "s", still(result))
                )
              end,
            }
          )
        end
        local ext = item.path:match("%.([^./]+)$")
        paw.pick.file(
          {
            title = "Find " .. name_of(item.path),
            extensions = ext and {ext} or nil,
            on_choose = function(path: string)
              relink_asking(
                item.path,
                path,
                function(found: types.MediaFound)
                  paw.notify(
                    string.format(
                      "%s: %d clip%s relinked, %d other file%s found; %s",
                      name_of(path),
                      found.clips,
                      found.clips == 1 and "" or "s",
                      found.found,
                      found.found == 1 and "" or "s",
                      still(found)
                    )
                  )
                end
              )
            end,
          }
        )
      end,
    }
  )
end

command.define(
  "media.relink",
  function(ctx: Context): Result
    local a, b = ctx.args[1], ctx.args[2]
    if a and b then
      relink_asking(
        tostring(a),
        tostring(b),
        function(result: types.MediaFound)
          paw.notify(
            string.format("%d clip%s relinked; %s", result.clips, result.clips == 1 and "" or "s", still(result))
          )
        end
      )
      return
    elseif a then
      local result = api.media_search(tostring(a))
      return paw.notify(
        string.format("found %d file%s; %s", result.found, result.found == 1 and "" or "s", still(result))
      )
    end
    M.relink_pick()
  end,
  {
    desc = "Find missing media: alone, choose a file or a directory; `media.relink <dir>` searches it; `media.relink <old> <new>`",
  }
)

command.define(
  "media.collect",
  function(): Result
    local result = api.media_collect()
    local n = #result.missing
    paw.notify(
      string.format(
        "copied %d file%s into %s%s",
        result.copied,
        result.copied == 1 and "" or "s",
        result.dir,
        n > 0 and string.format(" (%d missing, not copied)", n) or ""
      )
    )
  end,
  {desc = "Copy every sound file from outside the project's folder into its `media` folder"}
)

command.define(
  "collect",
  function(): Result
    if not api.project_get().path then
      return paw.notify("the project has no folder yet: `:w song` saves it first", "warn")
    end
    local parts, chains = api.part_collect()
    local clips = api.clip_collect()
    local result = api.media_collect()
    local n = #result.missing
    local said: {string} = {}
    if parts > 0 then
      said[#said + 1] = string.format("%d part%s, ", parts, parts == 1 and "" or "s")
    end
    if chains > 0 then
      said[#said + 1] = string.format("%d chain%s, ", chains, chains == 1 and "" or "s")
    end
    paw.notify(
      string.format(
        "%s%d clip%s and %d sound file%s are now the project's own%s; `:w` writes them into its folder",
        table.concat(said),
        clips,
        clips == 1 and "" or "s",
        result.copied,
        result.copied == 1 and "" or "s",
        n > 0 and string.format(" (%d missing, not copied)", n) or ""
      )
    )
  end,
  {
    desc = "Copy every file from outside the project's folder into it: parts, chains of devices, MIDI clip files and sound files",
  }
)

local tilde = util.tilde

-- The first edit of a clip that refers to a file outside the project.
events.on(
  kernel.clip_copied,
  function(e: kernel.ClipCopied)
    paw.notify(string.format("%s is now this project's own copy (was %s)", e.name, tilde(tostring(e.origin))))
  end
)
-- The first edit of a part or a chain from outside the project.
events.on(
  kernel.part_copied,
  function(e: kernel.PartCopied)
    paw.notify(string.format("the part %s is now this project's own copy (was %s)", e.name, tilde(tostring(e.origin))))
  end
)
events.on(
  kernel.chain_copied,
  function(e: kernel.PartCopied)
    paw.notify(
      string.format("the devices of %s are now this project's own copy (was %s)", e.name, tilde(tostring(e.origin)))
    )
  end
)

command.define(
  "media.missing",
  function(): Result
    local missing = api.media_missing()
    if #missing == 0 then
      return paw.notify("no media is missing")
    end
    local names: {string} = {}
    for i, path in ipairs(missing) do
      names[i] = name_of(path)
    end
    paw.notify(string.format("%d missing: %s; :media.relink finds them", #missing, table.concat(names, ", ")), "warn")
  end,
  {desc = "List the sound files the project plays that are not there"}
)

-- Audio clip operations that leave the source file alone ---------------------

local function need_audio_clip(): objects.Clip
  local clip = paw.cursor.clip()
  if not clip then
    paw.notify("no clip under the cursor", "warn")
    return nil
  end
  if clip.kind ~= "audio" then
    paw.notify("not an audio clip", "warn")
    return nil
  end
  return clip
end

local function id_of(clip: ClipRef): integer
  if clip is objects.Clip then
    return clip.id
  end
  return clip
end

--- Play an audio clip backwards: a `reverse` in its edit list, which leaves
--- its file as it is (a second reverse takes it away). Returns `{ edits }`.
function M.reverse(clip: ClipRef): types.ClipEdits
  return api.clip_reverse(id_of(clip))
end

--- A gain of `db` on a part of an audio clip, from `from` to `to` seconds
--- of what it plays, in its edit list. Returns how many edits it has.
function M.gain_part(clip: ClipRef, from: number, to: number, db: number): integer
  return api.clip_edit_add(id_of(clip), {kind = "gain", from = from, to = to, db = db})
end

--- Samples drawn over an audio clip's (a pencil fix), from `at` seconds of
--- what it plays, in one channel (0 or 1) or both, in its edit list.
--- Returns how many edits it has.
function M.pencil(clip: ClipRef, at: number, values: {number}, channel?: integer): integer
  return api.clip_edit_add(id_of(clip), {kind = "pencil", at = at, values = values, channel = channel})
end

--- An audio clip's edit list: `{ { kind, ... } }`.
function M.edits(clip: ClipRef): {types.AudioEdit}
  return api.clip_edits(id_of(clip))
end

--- Take away an audio clip's edit list. Returns how many edits it had.
function M.clear_edits(clip: ClipRef): integer
  return api.clip_edits_clear(id_of(clip))
end

--- What a job on audio clips calls when its result lands: the result, or
--- nil and why it failed.
local type JobDone = function(landed: types.ClipJobApplied, err: string)

--- A job on audio clips that runs in the background, by its number: what
--- it does, in words, and the name of its clip.
local record Job
  doing: string
  done_word: string
  name: string
  done: JobDone
end

local running: {integer: Job} = {}

--- The name of a clip, or its id when it has none.
local function clip_name(id: integer): string
  local fine, clip = pcall(api.clip_get, id) as (boolean, types.Clip)
  local name = fine and clip and clip.name
  return name and name ~= "" and name or ("clip " .. id)
end

--- Keep the job that a start gives, and say what it does or what it
--- stopped. Returns the number of the job, or nil when the same ask stopped
--- the job that ran.
local function started(asked: types.ClipJobAsked, job: Job): integer
  local stopped = asked.stopped and running[asked.stopped]
  if stopped then
    running[asked.stopped] = nil
  end
  if not asked.job then
    paw.notify("stopped " .. (stopped and stopped.doing or job.doing))
    return nil
  end
  running[asked.job] = job
  paw.notify(job.doing .. "…")
  return asked.job
end

--- Bring the loudest sample an audio clip plays to `level` dB (0) by its
--- gain. The work runs in the background: the new gain lands as one undo
--- step when it ends, and `done` (if given) gets `{ state, gain }`. The same
--- call again while it runs stops it. Returns the number of the job.
function M.normalize(clip: ClipRef, level?: number, done?: JobDone): integer
  local id = id_of(clip)
  local name = clip_name(id)
  local asked = api.clip_normalize(id, level)
  return started(asked, {doing = "normalizing " .. name, done_word = "normalize", name = name, done = done})
end

--- Join audio clips of one part into one clip that plays a new file: the
--- clips of the list, by id or as clips. A list of one clip joins it and
--- each audio clip that touches or overlaps it. Lua can also give one clip
--- without a list. The render runs in the background: the new clip lands
--- as one undo step when it ends, and `done` (if given) gets
--- `{ state, id, file, glued }`. Returns the number of the job.
function M.glue(clips: {ClipRef}, done?: JobDone): integer
  -- One clip given without a list (from Lua): a clip has an id, a list has none.
  local list = clips
  if type(clips) ~= "table" or (clips as objects.Clip).id ~= nil then
    list = {clips as ClipRef}
  end
  local ids: {integer} = {}
  for i, c in ipairs(list) do
    ids[i] = id_of(c)
  end
  local name = clip_name(ids[1])
  local asked = api.clip_glue(ids)
  return started(asked, {doing = "gluing " .. name, done_word = "glue", name = name, done = done})
end

--- Stop the job `job` of `M.normalize` or `M.glue`: nothing lands. Returns
--- true when it ran.
function M.stop(job: integer): boolean
  local stopped = running[job]
  running[job] = nil
  local ran = api.clip_job_cancel(job)
  if stopped and ran then
    paw.notify("stopped " .. stopped.doing)
  end
  return ran
end

--- What a job that landed says.
local function landed_message(job: Job, landed: types.ClipJobApplied): string
  local kept = landed.unused and ", and its file went to unused/" or ""
  if landed.state == "changed" then
    return string.format("%s changed before the %s ended: nothing is changed%s", job.name, job.done_word, kept)
  elseif landed.state == "gone" then
    return string.format("%s is gone: the %s is dropped%s", job.name, job.done_word, kept)
  elseif landed.gain then
    return string.format("%s: clip gain %+.1f dB", job.name, landed.gain)
  end
  return string.format("glued %d clips into %s", landed.glued, name_of(landed.file))
end

events.on(
  kernel.clip_job,
  function(e: kernel.ClipJobEnded)
    local job = running[e.job]
    if not job then
      return
    end
    running[e.job] = nil
    api.undo_checkpoint()
    local ok, landed = pcall(api.clip_job_apply, e.job) as (boolean, types.ClipJobApplied)
    if not ok then
      local why = tostring(landed)
      paw.notify(string.format("could not %s %s: %s", job.done_word, job.name, why), "error")
      if job.done then
        job.done(nil, why)
      end
      return
    end
    if landed.state == "done" then
      api.undo_label(job.done_word .. " " .. job.name)
      api.undo_checkpoint()
    end
    paw.notify(landed_message(job, landed), landed.state == "done" and "info" or "warn")
    if job.done then
      job.done(landed, nil)
    end
  end
)

--- The payload of `escape` (paw/keymap.tl): a listener that stopped
--- something sets `cancelled`.
local record Escaped
  cancelled: boolean
end

local escape: events.Event<Escaped> = events.event("escape")
events.on(
  escape,
  function(e: Escaped)
    local jobs: {integer} = {}
    for job in pairs(running) do
      jobs[#jobs + 1] = job
    end
    for _, job in ipairs(jobs) do
      if M.stop(job) then
        e.cancelled = true
      end
    end
  end
)

events.on(kernel.project_loaded, function() running = {} end)

command.define(
  "clip.reverse",
  function(): Result
    local clip = need_audio_clip()
    if not clip then
      return
    end
    local done = M.reverse(clip)
    paw.notify(
      string.format(
        "reversed %s (%d edit%s in its list; the file stays as it is)",
        clip.name,
        done.edits,
        done.edits == 1 and "" or "s"
      )
    )
  end,
  {desc = "Play the audio clip under the cursor backwards: an edit in its list; the file stays as it is"}
)

command.define(
  "clip.gain",
  function(ctx: Context): Result
    local clip = need_audio_clip()
    if not clip then
      return
    end
    local from, to, db = tonumber(ctx.args[1]), tonumber(ctx.args[2]), tonumber(ctx.args[3])
    if not (from and to and db) then
      return paw.notify("usage: clip.gain <from> <to> <dB>, in seconds of the clip: `clip.gain 1.2 1.3 -12`", "warn")
    end
    local ok, n = pcall(M.gain_part, clip, from, to, db)
    if not ok then
      return paw.notify(messages.reason(tostring(n)), "error")
    end
    paw.notify(
      string.format(
        "%s: %+g dB from %g s to %g s (%d edit%s in its list)", clip.name, db, from, to, n, n == 1 and "" or "s"
      )
    )
  end,
  {desc = "A gain on a part of the audio clip under the cursor, in seconds of the clip: `clip.gain 1.2 1.3 -12`"}
)

--- The least and the most gain of a clip, in dB.
local GAIN_MIN, GAIN_MAX = -60, 24

--- Change the gain of the whole audio clip `clip` by `db`, inside
--- -60 to +24 dB. Gives the new gain, or nil and why.
function M.gain_by(clip: objects.Clip, db: number): number, string
  local gain = math.max(GAIN_MIN, math.min(GAIN_MAX, clip.gain + db))
  if gain == clip.gain then
    return nil, string.format("%s is at %+g dB, the %s gain", clip.name, gain, db > 0 and "most" or "least")
  end
  api.clip_set(clip.id, {gain = gain})
  return gain
end

command.define(
  "clip.gain.by",
  function(ctx: Context): Result
    local clip = need_audio_clip()
    if not clip then
      return
    end
    local db = tonumber(ctx.args[1])
    if not db then
      return paw.notify("usage: clip.gain.by <dB>, for example `clip.gain.by -1`", "warn")
    end
    local before = clip.gain
    local gain, stop = M.gain_by(clip, db)
    if not gain then
      return paw.notify(stop, "warn")
    end
    paw.notify(string.format("%s: gain %+.1f dB → %+.1f dB", clip.name, before, gain))
  end,
  {desc = "Change the gain of the audio clip under the cursor by some dB: `clip.gain.by -1`"}
)

command.define(
  "clip.edits",
  function(): Result
    local clip = need_audio_clip()
    if not clip then
      return
    end
    local list = M.edits(clip)
    if #list == 0 then
      return paw.notify(clip.name .. " has no edits: it plays its file")
    end
    local lines: {string} = {}
    for i, e in ipairs(list) do
      if e.kind == "reverse" then
        lines[i] = string.format("%d. backwards", i)
      elseif e.kind == "gain" then
        lines[i] = string.format("%d. %+g dB from %.3f s to %.3f s of the sound", i, e.db, e.from, e.to)
      else
        lines[i] = string.format(
          "%d. %d samples drawn at %.3f s%s", i, #e.values, e.at, e.channel and (" in channel " .. e.channel) or ""
        )
      end
    end
    paw.ui.page("Edits of " .. clip.name, lines)
  end,
  {desc = "List the edit list of the audio clip under the cursor"}
)

command.define(
  "clip.edits.clear",
  function(): Result
    local clip = need_audio_clip()
    if not clip then
      return
    end
    local n = M.clear_edits(clip)
    paw.notify(
      n == 0 and (clip.name .. " has no edits")
        or string.format("%s plays its file again (%d edit%s taken away)", clip.name, n, n == 1 and "" or "s")
    )
  end,
  {desc = "Take away the edit list of the audio clip under the cursor: it plays its file again"}
)

command.define(
  "clip.normalize",
  function(ctx: Context): Result
    local clip = need_audio_clip()
    if not clip then
      return
    end
    M.normalize(clip, tonumber(ctx.args[1]) or 0)
  end,
  {desc = "Bring the audio clip's loudest sample to a level by its gain, in the background: `clip.normalize -1`"}
)

command.define(
  "clip.glue",
  function(): Result
    local clip = need_audio_clip()
    if not clip then
      return
    end
    M.glue({clip})
  end,
  {desc = "Join the audio clip under the cursor and those touching it into one clip (a new file), in the background"}
)

return M
