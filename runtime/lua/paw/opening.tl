--- Opening and bringing in files by their kind: a sound file on a part, a
--- chain file of devices alone, a folder of files, a project. `paw` holds
--- its functions (`paw.open`, `paw.import_audio`).
local type FormatsModule = require("paw.formats")
local type LoadingModule = require("paw.loading")
local type ObjectsModule = require("paw.objects")
local type kernel = require("paw.events.kernel")
local api = paw.api
local messages = require("paw.messages")
local cursor = paw.cursor

local type Part = ObjectsModule.Part
local type Clip = ObjectsModule.Clip

--- What `import_audio` takes: the part (or its id), a lane of that part
--- for sound (its first lane when absent) and the beat.
local record ImportOptions
  part: number | string
  lane: integer
  start: number
end

--- What `open` takes: how plugins load (see `paw.loading.open`), and the
--- words for the format of the file.
local record OpenOptions
  plugins_offline: boolean
  offline: {integer}
  all_online: boolean
  args: {string | integer: FormatsModule.Arg}
end

--- The chain file open alone: its path, its part, and whether the project
--- that holds it is still being opened.
local record ChainDocument
  path: string
  part: integer
  opening: boolean
end

--- The functions of this file that `paw` holds, and the chain file open
--- alone, if one is (see `open_chain`).
local record M
  type ImportOptions = ImportOptions
  type OpenOptions = OpenOptions
  type ChainDocument = ChainDocument
  chain_document: ChainDocument
  audio_extensions: {string}
end

--- Whether a path is a folder that is not a project: it opens as a list
--- of its files to edit (`paw.files`), not as a project.
function M.plain_folder(path: string): boolean
  return path ~= nil
    and path ~= ""
    and paw.files.is_dir(path)
    and not paw.project.is_folder(path)
    and not paw.nest.song_of(paw.files.path(path))
end

--- Sound files this program reads, by their endings.
M.audio_extensions = {"wav", "wave", "aif", "aiff", "flac", "mp3", "ogg", "oga"}

--- True if a path names a sound file, from its file ending.
function M.is_audio_file(path: string): boolean
  local ext = (tostring(path):match("%.([^./]+)$") or ""):lower()
  for _, known in ipairs(M.audio_extensions) do
    if ext == known then
      return true
    end
  end
  return false
end

--- Put a mark of the kind `cue` at each cue point of the sound file
--- `path` that the clip `clip` plays, with the label and the note of the
--- point, in one write of the marks. Returns how many marks it put, how
--- many points of the file paw did not read, and the most it reads.
local function cue_marks(path: string, clip: Clip): integer, integer, integer
  local start = paw.time.to_seconds(clip.start)
  local cues = api.media_cues(path)
  local marks: {paw.marks.Placed} = {}
  for _, cue in ipairs(cues.points) do
    local beat = paw.time.to_beat(start + cue.seconds)
    if beat < clip.start + clip.length then
      marks[#marks + 1] = {beat = beat, fields = {kind = "cue", name = cue.name, note = cue.note}}
    end
  end
  return paw.marks.add_all(marks), cues.left_out, cues.limit
end

--- Bring a sound file into the project: on a new part named after the
--- file (or on `opts.part`, and `opts.lane` of it), at the cursor (or
--- `opts.start`). Each cue point of the file becomes a mark of the kind
--- `cue`, up to a limit.
--- With `paw.opt.copy_imports`, the project plays a copy in its own
--- `media` folder.
--- Returns the clip, how many marks the cue points made, how many points
--- paw left out, and the limit.
function M.import_audio(path: string, opts?: ImportOptions): Clip, integer, integer, integer
  opts = opts or {}
  local name = (path:match("([^/]+)$") or path):gsub("%.[^.]+$", "")
  local source = path
  local made: Part
  if paw.opt.copy_imports then
    path = api.media_adopt(path)
  end
  local part = opts.part and paw.part(opts.part)
  if not part then
    part = paw.add_part({name = name, index = cursor.index() and cursor.index() + 1 or nil})
    made = part
  end
  local input: ObjectsModule.ClipInput = {
    start = opts.start or cursor.beat,
    file = path,
    name = name,
    lane = opts.lane,
  }
  local ok, clip = pcall(part.add_clip, part, input) as (boolean, Clip)
  if not ok then
    if made then
      made:remove()
    end
    error(messages.reason(clip as string), 0)
  end
  cursor.set_part(part)
  return clip, cue_marks(source, clip)
end

--- True if a path names a chain file of devices: a `devices.json`.
function M.is_chain_file(path: string): boolean
  return tostring(path):match("devices%.json$") ~= nil
end

--- Open a chain file (a `devices.json`) alone, as a new project with no
--- file: one part with its devices, and the devices view on it. `:w`
--- writes the chain back to its file. Returns the part.
function M.open_chain(path: string): Part
  local name = (path:gsub("/devices%.json$", ""):match("([^/]+)$") or path):gsub("%.json$", "")
  api.project_new()
  api.project_set({name = name})
  local part = paw.add_part({name = name})
  api.part_chain_file(part.id, path, false)
  api.undo_reset()
  M.chain_document = {path = path, part = part.id, opening = true}
  cursor.set_part(part)
  pcall(paw.ui.show, "devices")
  return part
end

paw.on(
  kernel.project_loaded,
  function()
    if M.chain_document and M.chain_document.opening then
      M.chain_document.opening = nil
    else
      M.chain_document = nil
    end
  end
)

--- True when `path` names a project folder that is not there yet: a
--- path with no file ending, as Vim opens a new file by its name.
function M.new_project_path(path: string): boolean
  return path ~= nil and path ~= "" and not api.fs_exists(path) and not path:match("%.[^./]+$")
end

--- Open what a path names: a folder that is no project as a list of its
--- files, a sound file as a new part, a folder that is not there as a new
--- empty project that `:w` makes, anything else as a project, with
--- plugins offline as `opts` says (see `paw.loading.open`). A subproject's
--- folder in a song (`song/nests/Bridge`) opens the song, inside it.
function M.open(path: string, opts?: OpenOptions)
  local loading = opts as LoadingModule.OpenOptions
  if paw.nest.song_of(path) then
    paw.notify(paw.nest.open(path, loading))
  elseif M.plain_folder(path) then
    paw.files.open(path, {here = true})
  elseif M.is_audio_file(path) then
    M.import_audio(path, {start = 0})
  elseif M.is_chain_file(path) then
    M.open_chain(path)
  elseif paw.midifile.is_clip_file(path) then
    paw.midifile.open_clip(path)
  elseif paw.formats.for_path(path, "import") then
    paw.formats.import(path, {merge = false, args = opts and opts.args or {}})
  elseif M.new_project_path(path) then
    api.project_new(path)
    paw.notify("new project " .. path:gsub("/+$", ""):match("[^/]*$") .. ": `:w` makes the folder")
  else
    paw.loading.open(path, loading)
  end
end

return M
