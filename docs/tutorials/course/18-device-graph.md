<!-- Made by extensions/tutor/make-docs.lua from the tutor's lessons. Do not edit: change the lesson and run it again. -->

# Lesson 18: Splits and parallel compression

*The lesson takes about ten minutes. To do it in paw, type `:ext.load tutor`, then `:tutor 18`.*

In this lesson, we compress a drum part in parallel. We keep the dry sound and add a copy of it that a compressor squeezes hard.

The chain of a part is a row of devices. A split is a device that sends the sound into two or more branches and adds them again at its end, so a chain can have a tree. A layer split gives each branch the whole sound. In the practice project, the drums have only the kit. We add a compressor, wrap it in a layer, and set the level of its branch.

## The idea

In the devices view, `h` `l` `j` `k` move from node to node. An operator such as `gs` takes a motion or a text object (`in` is the node under the cursor), and then it waits for the letter of the kind of split: `l` is a layer and `b` is a band. `\s` solos the branch under the cursor, and `+` `-` change its gain. Each change is one undo step.

## If you know Vim

The keys of the devices view work on nodes as the keys of Vim work on text. `d`, `y`, `p` and `gc` are the operators that you know, and `in` is a text object, as `iw` is.

## Steps

The tutor opens a practice project for the lesson, and it checks each step when you do it.

1. Press `<Space>dd` to show the devices of the drums. Then press `<C-w>k` to go up from the inspector to the devices view.
   - ✓ The devices view shows the drum kit as a card, and it has the keys.
2. `a` adds a device after the node under the cursor. Press `a`, type `compressor` and press `<CR>`.
   - ✓ The compressor is in the chain, after the kit.
3. Press `l` to go to the compressor.
   - *Hint:* `h` goes back to the kit.
   - ✓ The compressor is under the cursor.
4. `gs` wraps nodes in a split. `in` names the node under the cursor, and `l` is the letter of a layer. Press `gsin` and then `l`.
   - *Hint:* If the message asks for a kind of split, press `l`.
   - ✓ The compressor is in the first branch of a layer, and the second branch is empty, so it passes the dry sound.
5. `zo` opens the split, and `l` goes to its first branch. Press `zo`, then `l`.
   - ✓ The title says that the cursor is on branch 1.
6. `-` lowers the gain of a branch, and a count gives the step. Press `12-` to make the compressed copy 12 dB lower than the dry sound.
   - ✓ The first branch is at -12 dB. The second branch is still at 0 dB.
7. `\s` plays the branch under the cursor alone. Press `\s` to hear only the compressed copy, and press `\s` again to hear both.
   - ✓ The title said SOLO while the branch played alone.
8. Listen to the drums. Press `<Space><Space>`, and `<Space><Space>` to stop.
   - ✓ You hear the dry kit and a copy under it.
9. `u` undoes the last change, and each change is one step. Press `u` three times to take back the solo, the end of the solo and the gain of the branch.
   - *Hint:* Each of `\s`, `\s` and `12-` is one step.
   - ✓ The branch is at 0 dB again.
10. paw has racks, which are chains of devices that someone made for you. Press `a`, type `parallel crush` and read the preview at the right, and then press `<Esc>`.
    - ✓ The preview lists what the rack adds. It is the same layer that we made, with an EQ and a saturation.

## What we did

We compressed a drum part in parallel with a layer split, and we set the level and the solo of a branch. We saw that each step is one undo, and that paw has racks that make the same chain.

- Previous: [Ranges, :s and :g: edit by line](17-ranges.md)
- [All lessons](README.md)
