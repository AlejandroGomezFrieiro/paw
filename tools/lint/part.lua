-- The word part: paw calls its container a part, and no name, message,
-- comment or page calls it a track. The word "track" stays only in its
-- other senses: a track of a MIDI file, the sound track of a video, a track
-- of another program or file format (REAPER, DAWproject, OpenUtau), the
-- number of a track on an album, and to track a value.
-- tools/lint/part-allowed.txt holds a line for each file that keeps the
-- word in another sense.
local M = {}

M.allowed = "tools/lint/part-allowed.txt"
M.ok = function() return "the container is a part" end
M.what = 'the word "track"'
M.fix = "Call the container a part. If the word means a track of a MIDI file or of another program,"
  .. " give the file a line in tools/lint/part-allowed.txt with the reason"

-- The folders and files that the rule reads.
local ROOTS = {
  "README.md",
  "AGENTS.md",
  "CODING_STANDARDS.md",
  "CLAUDE.md",
  ".claude",
  "bench",
  "config",
  "crates",
  "docs",
  "examples",
  "extensions",
  "fuzz",
  "runtime",
  "tests",
  "tools",
  "web",
}

-- Text that is not paw's own, or that records the past: the vendored
-- compiler and library, the guides of Rust that come from outside, the
-- engine of OpenUtau (its words are its own), the paused window, dated logs
-- and results of benchmarks, and the recordings of the terminal. This rule
-- and its list are left out too, the checkouts of agents inside the
-- owner's checkout, and what tools/apidoc.lua makes from the doc comments
-- that this rule reads in their source (git does not keep it).
local SKIP = {
  "runtime/lua/tl.lua",
  "runtime/lua/compat53/",
  ".claude/skills/rust-skills/rules/",
  "crates/paw-gui/",
  "extensions/utau/engine/",
  "bench/RESULTS.md",
  "bench/results/",
  "tools/lint/part.lua",
  "tools/lint/part-allowed.txt",
  "docs/reference/api.md",
  "runtime/meta/",
  ".claude/worktrees/",
}

local TEXT = {}
for _, ext in ipairs({
  "rs",
  "lua",
  "tl",
  "md",
  "toml",
  "sh",
  "txt",
  "json",
  "jsonl",
  "nix",
  "py",
  "js",
  "mjs",
  "yml",
  "yaml",
  "chain",
  "ini",
}) do
  TEXT[ext] = true
end

-- Words that contain "track" in a sense that is not the container.
local OTHER = {
  "track_caller", -- a Rust attribute
  "tracker", -- a pitch tracker, a music tracker
  "tracking",
  "tracked", -- also untracked
  "heaptrack", -- a profiler
  "keytrack", -- SFZ opcodes
  "veltrack",
  "soundtrack",
  "tracktion", -- another program
  "trackpad",
}

local function under_roots(path)
  for _, root in ipairs(ROOTS) do
    if path == root or path:sub(1, #root + 1) == root .. "/" then return true end
  end
  return false
end

function M.wants(path)
  if not (TEXT[path:match("%.([%w]+)$") or ""] and under_roots(path)) then return false end
  if path:find("/node_modules/", 1, true) or path:find("/target/", 1, true) then return false end
  for _, prefix in ipairs(SKIP) do
    if path:sub(1, #prefix) == prefix then return false end
  end
  return true
end

--- The uses of the word "track" in a text, in any case and inside names
--- (`TrackId`, `file_track`): the line of each. The words of `OTHER` do not
--- count.
function M.uses(text)
  local out = {}
  local n = 0
  for line in (text .. "\n"):gmatch("([^\n]*)\n") do
    n = n + 1
    local low = line:lower()
    if low:find("track", 1, true) then
      for _, word in ipairs(OTHER) do
        low = low:gsub(word, "")
      end
      for _ in low:gmatch("track") do
        out[#out + 1] = n
      end
    end
  end
  return out
end

return M
