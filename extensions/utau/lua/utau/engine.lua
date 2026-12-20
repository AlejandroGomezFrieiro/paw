-- The paw-utau-engine process and the connection to it.
--
-- The engine connects to a socket this side listens on. Reading never blocks: `pump` takes
-- whatever has arrived and hands each message to `handlers[name]`. The
-- process and socket handles are kept in `paw.state`, so that after
-- `:reload` the old engine can be stopped rather than left running.
local api = paw.api
local proto = require("utau.proto")

local M = {
  state = "off", -- off, missing, starting, ready, failed
  reason = nil, -- why it is missing or failed
  --- The program that runs, or that ran last.
  path = nil,
  info = nil, -- the engine's Hello
  handlers = {}, -- message name -> function(message, frame)
  on_connect = nil, -- called once the socket is up, to send the project
}

local link -- { proc, listener, conn, path, chunks }
--- The most time in ms that one pump gives the handlers. The frames that
--- arrived after it wait for the next pump: a burst of messages (the
--- phonemes and the audio of a whole song) never holds a key for long.
--- One frame always runs to its end, so a slow handler can pass it.
local PUMP_BUDGET_MS = 50
--- The frames from the engine that no handler had yet, in order from
--- `first` to `last`.
local queue = { first = 1, last = 0 }
local poller -- the timer of `pump` while there is a link: no event tells of data on a socket

local exists = paw.api.fs_exists

--- The environment where `find` looks for the engine: a test gives its own.
M.getenv = os.getenv

--- Where the engine is: the `utau_engine` option, `$PAW_UTAU_ENGINE`, the
--- one built with the extension (`bin/` beside it, where the Nix package
--- puts it), or `paw-utau-engine` on the PATH. Nil and why when there is
--- none, or when the option names a file that is not there. The why names
--- each place that it looked.
function M.find()
  local set = paw.opt.utau_engine
  if set and set ~= "" and not exists(set) then
    return nil,
      "the option utau_engine names " .. set .. ", and no file is there: set it to the path of paw-utau-engine"
  end
  if set and set ~= "" then return set end
  local env = M.getenv("PAW_UTAU_ENGINE")
  if env and env ~= "" and exists(env) then return env end
  local loaded = paw.ext.loaded.utau
  local beside = loaded and loaded.path .. "/bin/paw-utau-engine"
  if beside and exists(beside) then return beside end
  for dir in (M.getenv("PATH") or ""):gmatch("[^:]+") do
    if exists(dir .. "/paw-utau-engine") then return dir .. "/paw-utau-engine" end
  end
  local looked = {
    "the option utau_engine (not set)",
    env and env ~= "" and ("$PAW_UTAU_ENGINE " .. env .. " (no file)") or "$PAW_UTAU_ENGINE (not set)",
    (beside or "<extension>/bin/paw-utau-engine") .. " (no file)",
    "PATH (no match)",
  }
  return nil, "paw-utau-engine not found. Looked at: " .. table.concat(looked, ", ")
end

--- The engine's own log file.
function M.log_path() return api.env().cache_dir .. "/utau-engine.log" end

local function socket_path()
  local dir = api.env().runtime_dir or os.getenv("TMPDIR") or "/tmp"
  return string.format("%s/paw-utau/engine-%d-%d.sock", dir, os.time(), math.floor(api.real_ms() * 1000) % 1000000)
end

local function save()
  paw.state.utau_link = link and { proc = link.proc, listener = link.listener, conn = link.conn, path = link.path }
end

--- End the link: no timer looks at the engine after it.
local function unlink()
  link = nil
  queue = { first = 1, last = 0 }
  paw.cancel(poller)
  poller = nil
  save()
end

--- Send an encoded frame. Returns false when there is no connection.
function M.send(frame)
  if not (link and link.conn and M.state ~= "failed") then return false end
  local ok, err = pcall(api.sock_write, link.conn, frame)
  if not ok then
    M.fail("lost the engine: " .. tostring(err))
    return false
  end
  return true
end

function M.connected() return link ~= nil and link.conn ~= nil end

--- Stop the engine, politely if it is listening.
function M.stop()
  if not link then return end
  if link.conn then
    pcall(api.sock_write, link.conn, proto.encode.shutdown())
    api.sock_close(link.conn)
  end
  if link.listener then api.sock_close(link.listener) end
  if link.proc then
    -- It exits on its own after Shutdown; give it a moment, then insist.
    local deadline = api.real_ms() + 2000
    while api.real_ms() < deadline and api.proc_status(link.proc).running do
      api.sleep(20)
    end
    api.proc_kill(link.proc)
  end
  unlink()
  M.state, M.info = "off", nil
end

function M.fail(reason)
  M.state, M.reason = "failed", reason
  if link then
    if link.conn then api.sock_close(link.conn) end
    if link.listener then api.sock_close(link.listener) end
    if link.proc then api.proc_kill(link.proc) end
  end
  unlink()
  paw.notify("utau: " .. reason, "error")
end

--- Start the engine unless it is running. Returns whether it is starting or up.
function M.start()
  if link then return true end
  local engine, why = M.find()
  if not engine then
    M.state, M.reason = "missing", why
    paw.notify("utau: " .. why, "warn")
    return false
  end
  local path = socket_path()
  local listener = api.sock_listen(path)
  local argv = { engine, "--socket", path, "--log-level", paw.opt.utau_log_level }
  local function flag(name, value)
    if value and value ~= "" then
      argv[#argv + 1] = name
      argv[#argv + 1] = value
    end
  end
  flag(
    "--openutau-dir",
    paw.opt.utau_openutau_dir ~= "" and paw.opt.utau_openutau_dir or os.getenv("PAW_UTAU_OPENUTAU_DIR")
  )
  flag("--data-dir", paw.opt.utau_data_dir)
  flag("--cache-dir", paw.opt.utau_cache_dir)
  local made, why = paw.fs.ensure_dir(api.env().cache_dir)
  if not made then
    api.sock_close(listener)
    M.state, M.reason = "failed", why
    return false
  end
  local ok, proc = pcall(api.proc_spawn, argv, { log = M.log_path() })
  if not ok then
    api.sock_close(listener)
    M.state, M.reason = "failed", tostring(proc)
    return false
  end
  link = { proc = proc, listener = listener, path = path, chunks = {}, started = api.now() }
  M.state, M.reason, M.info, M.path = "starting", nil, nil, engine
  save()
  poller = paw.every(25, function()
    if M.pump() then api.ui_redraw() end
  end)
  return true
end

--- Stop an engine a previous Lua state started, before `:reload`. Its
--- connection may be in the middle of a frame, so a fresh start is safer
--- than picking it up.
function M.reset_stale()
  local saved = paw.state.utau_link
  if not saved or link then return end
  paw.state.utau_link = nil
  if saved.conn then pcall(api.sock_close, saved.conn) end
  if saved.listener then pcall(api.sock_close, saved.listener) end
  if saved.proc then pcall(api.proc_kill, saved.proc) end
end

--- OpenUtau's data folder the engine reads voicebanks from, or nil for
--- its own default (`$XDG_DATA_HOME/OpenUtau`).
function M.openutau_dir()
  local dir = paw.opt.utau_openutau_dir ~= "" and paw.opt.utau_openutau_dir or os.getenv("PAW_UTAU_OPENUTAU_DIR")
  if dir and dir ~= "" then return dir end
end

local temps = 0

--- A path for a temporary file, in `$TMPDIR` (or /tmp).
function M.tmp(suffix)
  temps = temps + 1
  local dir = os.getenv("TMPDIR")
  if not dir or dir == "" then dir = "/tmp" end
  return string.format("%s/paw-utau-%d-%d-%d%s", dir, api.env().pid, os.time(), temps, suffix or "")
end

--- Run the engine once for one of its one-shot modes (`--convert`,
--- `--export`, `--install`), waiting up to `seconds`. Returns the exit code
--- and what it printed.
function M.tool(args, seconds)
  local exe, why = M.find()
  if not exe then error(why, 0) end
  local argv = { exe }
  for _, a in ipairs(args) do
    argv[#argv + 1] = a
  end
  local dir = M.openutau_dir()
  if dir then
    argv[#argv + 1] = "--openutau-dir"
    argv[#argv + 1] = dir
  end
  local out = M.tmp(".log")
  local proc = api.proc_spawn(argv, { log = out })
  local deadline = api.real_ms() + (seconds or 120) * 1000
  while api.proc_status(proc).running do
    if api.real_ms() > deadline then
      api.proc_kill(proc)
      os.remove(out)
      error("paw-utau-engine took too long", 0)
    end
    api.sleep(20)
  end
  local code = api.proc_status(proc).code
  api.proc_kill(proc)
  local text = paw.fs.read(out) or ""
  os.remove(out)
  return code, text
end

--- What the extension says of the protocol of the engine's Hello: nil
--- when it is the same or newer, "warn" and the words when its minor
--- version is older, "fail" and the words when its major version differs.
function M.check_version(info)
  local major, minor = proto.version_parts(info.version or 0)
  local want_major, want_minor = proto.version_parts(proto.VERSION)
  local at = string.format("the engine at %s speaks protocol %d.%d", tostring(M.path), major, minor)
  local again = "Build the engine again (nix build .#utau-engine) or set utau_engine to a new one."
  if major ~= want_major then
    return "fail", string.format("%s, and this extension speaks %d.%d. %s", at, want_major, want_minor, again)
  end
  if minor >= want_minor then return nil end
  local lost = {}
  for added = minor + 1, want_minor do
    lost[#lost + 1] = proto.ADDED[added]
  end
  return "warn",
    string.format(
      "%s, and this extension needs %d.%d. %s %s",
      at,
      want_major,
      want_minor,
      table.concat(lost, " "),
      again
    )
end

local function hello(message)
  local verdict, words = M.check_version(message)
  if verdict == "fail" then return M.fail(words) end
  M.info, M.state = message, "ready"
  if verdict == "warn" then paw.notify("utau: " .. words, "warn") end
end

local function dispatch(frame)
  local name = proto.name[frame.type]
  local ok, message = pcall(proto.message, frame)
  if not ok then return paw.notify("utau: bad " .. tostring(name) .. " message: " .. tostring(message), "warn") end
  if frame.type == proto.type.Hello then
    hello(message)
    if M.state ~= "ready" then return end
  elseif frame.type == proto.type.Ping then
    M.send(proto.encode.pong(message.nonce))
  end
  local handler = name and M.handlers[name]
  if handler then paw.try(handler, message, frame) end
end

--- Put frames from the engine after the frames that wait. A Ping gets its
--- Pong at once, so the engine does not take a burst for a hang.
function M.receive(frames)
  for _, frame in ipairs(frames) do
    if frame.type == proto.type.Ping then
      dispatch(frame)
    else
      queue.last = queue.last + 1
      queue[queue.last] = frame
    end
  end
end

--- Hand the frames that wait to their handlers, in order, until `budget`
--- ms are spent; one frame at least. Each frame leaves the queue before
--- its handler runs: a handler that fails or is stopped does not run
--- again, and the frames after it wait. Returns whether it handed any.
function M.dispatch(budget)
  if queue.first > queue.last then return false end
  local stop = api.real_ms() + budget
  repeat
    local frame = queue[queue.first]
    queue[queue.first] = nil
    queue.first = queue.first + 1
    dispatch(frame)
  until queue.first > queue.last or api.real_ms() >= stop
  return true
end

--- Read whatever the engine has sent and act on it. Returns whether
--- anything arrived.
function M.pump()
  if not link then return false end
  local got = false
  if not link.conn then
    local conn = api.sock_accept(link.listener)
    if conn then
      link.conn = conn
      save()
      M.send(proto.encode.hello(0))
      if M.on_connect then paw.try(M.on_connect) end
    end
  end
  if link and link.conn then
    while true do
      local chunk = api.sock_read(link.conn, 4 * 1024 * 1024)
      if chunk == nil then
        M.fail("the engine closed the connection (see " .. M.log_path() .. ")")
        return got
      end
      if chunk == "" then break end
      link.chunks[#link.chunks + 1] = chunk
      got = true
    end
    if got then
      local ok, frames, rest = pcall(proto.split, table.concat(link.chunks))
      if not ok then
        M.fail("the engine sent something unreadable: " .. tostring(frames))
        return got
      end
      link.chunks = { rest }
      M.receive(frames)
    end
    got = M.dispatch(PUMP_BUDGET_MS) or got
  end
  if link and link.proc then
    local status = api.proc_status(link.proc)
    if not status.running then
      M.fail(string.format("the engine exited (code %s); its log is %s", tostring(status.code), M.log_path()))
    end
  end
  return got
end

return M
