# How to record takes over a loop and comp them

You can record many takes of one part, and then make one part from the
best pieces. The steps assume that the part has an input (see
[How to record a guitar or a bass](record-a-guitar-or-a-bass.md)). Each
key and command is in [Takes](../reference/takes.md).

## Record the takes

1. Select the bars of the part in visual mode, and press `gl` to loop
   them. Then arm the part with `r`.
2. Put the cursor at the loop start, or before it, and press `R`.
3. Play the part again each time round the loop.
4. Press `<Space><Space>` to stop. The clip shows the number of takes, for
   example `take 3 ‹3/3›`, and the last take plays.

A time round counts if it got to at least half of the loop.

You can also record audio again over a clip, with or without the loop.
Put the cursor where the clip starts and press `R`. The new recording
becomes the take that plays, and the clip keeps the old recording as
another take. Only a recording on the lane of the clip becomes its take.
When the part has two armed audio lanes, each lane records its own take,
as [Clip lanes as rows](../reference/arrange-view.md#clip-lanes-as-rows)
describes.

The part plays the input of one of the lanes. To hear the input of the
second lane too, put the cursor on its row and type `:lane.strip`, which gives
the lane a strip of its own.

## Comp in the terminal

1. Put the cursor on the clip and press `za` to show the take lanes below
   the part. If the clip is in a fold or a region, `za` folds that, so
   press `zt` instead.
2. Press `j` to go down onto the lane of a take. To hear the takes, press
   `]` and `[` there.
3. For each range where a different take is better, do the following:
   1. Go to the lane of that take, and select the time range in visual
      mode.
   2. Press `\c`. paw cuts the clip at the ends of the selection, and the
      take of the lane plays there. The message line says the take and the
      range.
4. To give a full piece the take of the lane, put the cursor in the piece
   and press `\c` with no selection.
5. Press `K` to see the take that plays in the piece and the pieces of the
   comp. Press `za` to hide the lanes again.

## Comp in the graphical window

1. Open the menu of the part and show the take lanes.
2. On the lane of the best take, press and drag across the time range.
   When you let go, that take plays over the range. To leave the grid,
   hold Shift while you drag.
3. To select a take for a full piece, click its lane over the piece.

## Finish

1. Listen to the comp. To change a choice, swipe or select again, because
   each piece keeps all its takes.
2. To delete the takes that do not play, type `:take.keep`. To do this for
   many clips at once, select them in visual mode first. Each selected clip
   with takes keeps the take that plays, and one `u` undoes all of them.
3. If you want to keep the other takes on new parts instead, type
   `:take.explode`.
