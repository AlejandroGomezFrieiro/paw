local store = require("paw.store")

--- The rack templates that paw gives (kind `rack` of the template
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
    file = "Parallel crush.chain",
    text = [[
chain 1 "Parallel crush"
layer "Crush"
  | Dry
  | Crush gain=-12dB
    compressor threshold=-30dB ratio=20 attack=0.1ms release=50ms makeup=9dB
    eq b1_on=On b1_freq=200Hz b8_on=On b8_freq=5kHz
    saturation drive=9dB curve=Tube
checks
  latency <= 6ms
  gain pink -20dB = 0dB +- 3dB
  peak <= -3dB
]],
  },
  {
    file = "Metal guitar bus.chain",
    text = [[
chain 1 "Metal guitar bus"
eq b1_on=On b1_freq=90Hz b8_on=On b8_freq=9kHz
band "Tame" xover=150Hz,2.5kHz
  | Low
    compressor threshold=-24dB ratio=4 attack=1ms release=60ms -- key Kick
  | Mid
    eq b3_freq=400Hz b3_gain=-2dB
  | Fizz
    compressor threshold=-30dB ratio=3 attack=1ms release=80ms
layer "Crush"
  | Dry
  | Crush gain=-12dB
    compressor threshold=-30dB ratio=20 attack=0.1ms release=50ms makeup=12dB
    eq b1_on=On b1_freq=200Hz b8_on=On b8_freq=5kHz
    saturation drive=9dB curve=Tube
ms "Width"
  | Mid
  | Side gain=1.5dB
    eq b1_on=On b1_freq=250Hz
    saturation drive=3dB
rack "Glue"
  saturation drive=2dB
  compressor attack=30ms
  band "Pocket" xover=300Hz,6kHz
    | Low
    | Voice
      compressor threshold=-30dB attack=5ms release=120ms -- key Vocal
    | High
  utility gain=5dB
  meter
checks
  latency <= 6ms
  gain pink -20dB = 0dB +- 3dB
  peak pink -6dB <= 0dB
]],
  },
  {
    file = "Drum bus smash.chain",
    text = [[
chain 1 "Drum bus smash"
eq b1_on=On b1_freq=30Hz b3_freq=400Hz b3_gain=-2dB
layer "Crush"
  | Dry
  | Crush gain=-9dB
    compressor threshold=-30dB ratio=20 attack=0.1ms release=50ms makeup=12dB
    eq b2_gain=3dB b7_gain=3dB
    saturation drive=4dB
compressor ratio=4 attack=30ms auto_release=On
band "Peaks" xover=150Hz
  | Low
    compressor threshold=-9dB ratio=20 attack=0.1ms release=40ms
  | High
    compressor threshold=-8dB ratio=20 attack=0.1ms release=40ms
eq b2_gain=-1dB b7_gain=1dB
meter
checks
  latency <= 6ms
  gain pink -20dB = 0dB +- 3dB
  peak pink -6dB <= 0dB
]],
  },
  {
    file = "Scream vocal.chain",
    text = [[
chain 1 "Scream vocal"
eq b1_on=On b1_freq=100Hz
band "De-ess" xover=6kHz
  | Body
  | Ess
    compressor threshold=-30dB ratio=4 attack=0.5ms release=40ms
rack "Level"
  compressor threshold=-12dB ratio=8 attack=0.1ms release=40ms
  compressor threshold=-24dB ratio=3 attack=20ms release=200ms makeup=3dB
eq b5_freq=3kHz b5_gain=3dB b7_gain=2dB
layer "Scream"
  | Dry
  | Dirt gain=-14dB
    saturation drive=18dB curve="Hard clip"
    eq b1_on=On b1_freq=500Hz b8_on=On b8_freq=4kHz
    compressor threshold=-20dB ratio=10 attack=1ms release=60ms
band "Soft de-ess" xover=7kHz
  | Body
  | Ess
    compressor threshold=-30dB attack=0.5ms release=40ms
checks
  latency <= 6ms
  gain pink -20dB = 0dB +- 3dB
  peak pink -6dB <= 0dB
]],
  },
  {
    file = "Bass split.chain",
    text = [[
chain 1 "Bass split"
eq b1_on=On b1_freq=40Hz
band "Split" xover=100Hz,2.5kHz
  | Sub
    compressor threshold=-20dB ratio=4 release=120ms
  | Drive
    eq b1_on=On b1_freq=250Hz
    saturation drive=12dB curve=Tube
  | Top gain=-6dB
compressor threshold=-12dB ratio=8 attack=0.5ms release=40ms
compressor threshold=-24dB ratio=4 attack=20ms release=200ms makeup=6dB
eq b3_freq=400Hz b3_gain=-2dB b5_gain=2dB b8_on=On b8_freq=7kHz
checks
  latency <= 6ms
  gain pink -20dB = 0dB +- 3dB
  peak pink -6dB <= 0dB
]],
  },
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
    store.provide("rack", t.file, t.text)
  end
end

return Templates
