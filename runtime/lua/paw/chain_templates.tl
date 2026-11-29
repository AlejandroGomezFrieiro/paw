local store = require("paw.store")

--- The chain templates that paw gives (kind `chain` of the template
--- store): chains of built-in devices only, each with a `checks` block
--- that `paw chain test` measures. The suite runs the checks of each one.
local record Templates
  --- Each template: its file name and its text.
  record Template
    file: string
    text: string
  end
  list: {Template}
end

Templates.list = {
  {
    file = "vocal.chain",
    text = [[
chain 1 "Vocal"
eq b1_on=On b1_freq=100Hz
compressor threshold=-24dB ratio=3 attack=5ms makeup=5dB
limiter
checks
  latency <= 6ms
  gain pink -20dB = 0dB +- 3dB
  peak <= -0.9dB
  peak pink -6dB <= -0.9dB
]],
  },
  {
    file = "drum-bus.chain",
    text = [[
chain 1 "Drum bus"
compressor threshold=-20dB ratio=4 attack=30ms release=100ms
saturation drive=3dB
limiter ceiling=-0.3dB
checks
  latency <= 6ms
  gain pink -20dB = 0dB +- 3dB
  peak pink -6dB <= -0.2dB
]],
  },
  {
    file = "master-safety.chain",
    text = [[
chain 1 "Master safety"
limiter
checks
  latency <= 6ms
  gain pink -20dB = 0dB +- 0.5dB
  peak pink 0dB <= -0.9dB
]],
  },
}

--- Put each template into the bundled layer of the store.
function Templates.provide()
  for _, t in ipairs(Templates.list) do
    store.provide("chain", t.file, t.text)
  end
end

return Templates
