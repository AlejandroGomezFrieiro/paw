-- The music font: what the engraver reads of it, behind one function.
--
-- `smufl.font(name)` gives the font's SMuFL metadata in a form the engraver
-- uses: `defaults` (the engraving defaults, in staff spaces: line, stem and
-- beam thicknesses and so on), and `glyphs[name]` with each glyph's code
-- point `cp`, bounding box `bbox` ({ sw x, sw y, ne x, ne y }) and `anchors`
-- (`stemUpSE` and the like), in staff spaces with y up as SMuFL gives them.
-- A glyph that the font does not draw (Leland has no slash head) is
-- Bravura's, which has every glyph of SMuFL: its `font` says so.
--
-- It is read from the fonts the kernel embeds for its rasterizer
-- (`paw.api.smufl`), which also gives a frontend that cannot draw the font
-- each glyph's outline (`paw.canvas.glyph_outline`).
local M = { fonts = {} }

M.DEFAULT = "Leland"
M.COMPLETE = "Bravura"

--- A glyph by name, made from the metadata the first time it is asked for.
--- `lends(name)` gives the glyph of another font.
local function glyphs_of(meta, lends)
  local boxes, anchored = meta.glyphBBoxes or {}, meta.glyphsWithAnchors or {}
  return setmetatable({}, {
    __index = function(t, gname)
      local cp = meta.glyphs[gname]
      if not cp then return nil end
      local lent = lends and not boxes[gname] and lends(gname)
      if lent then
        t[gname] = lent
        return lent
      end
      local own = { cp = cp, font = meta.fontName }
      local bb = boxes[gname]
      if bb then own.bbox = { bb.bBoxSW[1], bb.bBoxSW[2], bb.bBoxNE[1], bb.bBoxNE[2] } end
      if anchored[gname] then
        own.anchors = {}
        for k, v in pairs(anchored[gname]) do
          own.anchors[k] = { v[1], v[2] }
        end
      end
      t[gname] = own
      return own
    end,
  })
end

--- The font `name` (Leland when nil, or when the kernel has no such font),
--- read once.
function M.font(name)
  name = name or M.DEFAULT
  if M.fonts[name] then return M.fonts[name] end
  local meta = paw.api.smufl(name) or paw.api.smufl(M.DEFAULT)
  local lends = meta.fontName ~= M.COMPLETE and function(gname) return M.font(M.COMPLETE).glyphs[gname] end or nil
  local font = { name = meta.fontName, defaults = meta.engravingDefaults, glyphs = glyphs_of(meta, lends) }
  M.fonts[name] = font
  return font
end

return M
