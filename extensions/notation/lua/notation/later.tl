--- Pages laid between two keys. A long score takes longer to lay out than a
--- key may wait, so what shows stays until the new pages are ready:
---
---   later.ask(name, key, work)   do `work` for `key`, then what is asked next
---   later.run(name, work, ms)    do `work` once, after a rest of `ms`
---   later.stop(name)             what was asked for is not needed now
---
--- `work(pause)` calls `pause` wherever it can stop: often, because a job of
--- `paw.slices` gives it a few milliseconds at a time. When a key asks for
--- something else, the work that runs is finished first, and then the last
--- thing that was asked for is done. So a key that is held shows its way,
--- and the pages do not wait for its end.
local api = paw.api

local type Work = function(pause: function())

--- What was asked for last under a name, until its work ends.
local record Wish
  key: string
  work: Work
end

local record M
  type Work = Work
end

local wishes: {string: Wish} = {}

--- Do `work` in slices of a job, the first one after `rest` milliseconds.
function M.run(name: string, work: Work, rest?: number)
  local deadline = math.huge
  local go = coroutine.wrap(
    function(): boolean
      work(
        function()
          -- The manual clock of the tests does not move inside a slice.
          if api.clock() ~= "manual" and api.real_ms() >= deadline then
            coroutine.yield(false)
          end
        end
      )
      return true
    end
  )
  paw.slices(name, function(ms: number): boolean deadline = api.real_ms() + ms; return go() end, {after = rest or 0})
end

--- Do `work` for `key` between keys, unless it is what was asked for last.
function M.ask(name: string, key: string, work: Work)
  local wish = wishes[name]
  local busy = paw.slices.job(name)
  if busy and wish and wish.key == key then
    return
  end
  wishes[name] = {key = key, work = work}
  if busy then
    return
  end
  M.run(
    name,
    function(pause: function())
      repeat
        local now = wishes[name]
        now.work(pause)
        pause()
      until wishes[name] == now
      wishes[name] = nil
    end
  )
end

--- Stop the work of a name.
function M.stop(name: string)
  wishes[name] = nil
  paw.slices.stop(name)
end

return M
