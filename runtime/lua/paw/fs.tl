local api = require("paw.api")
local messages = require("paw.messages")
local util = require("paw.util")

--- Files: read a file, make a folder, and write text and the JSON files
--- that paw and the extensions keep. Each function gives nil and a message on a missing or
--- wrong file, and does not raise.
local record M
end

--- The whole content of the file `path`, as bytes. Gives nil and a
--- message that names the file when it cannot be read:
--- `paw.fs.read("notes.txt")`.
function M.read(path: string): string, string
  if not (path is string) then
    return nil, "no file name"
  end
  local file, why = io.open(path, "rb")
  if not file then
    return nil, why
  end
  local text = file:read("*a")
  file:close()
  if not text then
    return nil, path .. ": cannot be read"
  end
  return text
end

--- The value that the JSON file `path` holds. Gives nil and a message
--- that names the file when it cannot be read or does not hold JSON.
function M.read_json(path: string): util.Data, string
  local text, why = M.read(path)
  if not text then
    return nil, why
  end
  local value, bad = api.json_decode(text)
  if value == nil then
    return nil, path .. ": " .. tostring(bad or "no JSON value")
  end
  return value as util.Data
end

--- The folder of the project at `path`: `path`, or the folder of its
--- `project.toml`, with no `/` at the end:
--- `paw.fs.project_folder("songs/demo/project.toml")` gives `songs/demo`.
function M.project_folder(path: string): string
  return (path:gsub("/+$", ""):gsub("/project%.toml$", ""))
end

--- Make the folder `path` and each folder above it that is missing. Gives
--- true, or nil and a message that names the folder:
--- `paw.fs.ensure_dir(paw.api.env().cache_dir .. "/mine")`.
function M.ensure_dir(path: string): boolean, string
  local ok, err = pcall(api.fs_mkdir, path) as (boolean, string)
  if not ok then
    return nil, messages.reason(err)
  end
  return true
end

--- Write `text` to the file `path`, and make its folder first. The file
--- holds the old text or all of the new text at each moment. Gives true,
--- or nil and a message that names the file.
function M.write_text(path: string, text: string): boolean, string
  local made, why = M.ensure_dir(util.dirname(path))
  if not made then
    return nil, why
  end
  local ok, err = util.write_file(path, text)
  if not ok then
    return nil, path .. ": " .. err
  end
  return true
end

--- Write `value` to the file `path` as JSON that a person can read, and
--- make its folder first. The file holds the old text or all of the new
--- text at each moment. Gives true, or nil and a message that names the
--- file.
function M.write_json<T>(path: string, value: T): boolean, string
  local encoded, text = pcall(api.json_encode, value, true) as (boolean, string)
  if not encoded then
    return nil, path .. ": " .. tostring(text):match("^[^\n]*")
  end
  return M.write_text(path, text .. "\n")
end

return M
