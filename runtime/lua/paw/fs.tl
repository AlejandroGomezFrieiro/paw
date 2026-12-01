local api = require("paw.api")
local util = require("paw.util")

--- Files: read a file, and read and write the JSON files that paw and the
--- extensions keep. Each function gives nil and a message on a missing or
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

--- Write `value` to the file `path` as JSON that a person can read, and
--- make its folder first. The file holds the old text or all of the new
--- text at each moment. Gives true, or nil and a message that names the
--- file.
function M.write_json<T>(path: string, value: T): boolean, string
  local encoded, text = pcall(api.json_encode, value, true) as (boolean, string)
  if not encoded then
    return nil, path .. ": " .. tostring(text):match("^[^\n]*")
  end
  pcall(api.fs_mkdir, util.dirname(path))
  local ok, why = util.write_file(path, text .. "\n")
  if not ok then
    return nil, path .. ": " .. why
  end
  return true
end

return M
