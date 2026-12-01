# Comments

The comments extension adds comments to the timeline. A comments clip holds notes in words, each at a beat of the clip, and the arrange view shows them inside the clip. The clips make no sound, so a project plays the same with or without the extension. The extension is written in Teal, in one file, [init.tl](init.tl), and it is the smallest example of a kind of clip.

```lua
paw.ext.load("extensions/comments")   -- or type :ext.load comments
```

## Try it

1. Type `:ext.load comments`, then `:part.add comments`. A comments part comes under the cursor.
2. Press `i`, then `m`, then `Esc`. A comments clip is on the part, at the cursor.
3. Put the cursor on the clip and press `Enter`. Type `check the bass` and press `Enter` again. The clip shows `▸check the bass` at the cursor's beat, and its label says `1 comment`.
4. Press `K`. The float says `Comments clip · 1 comment, the first: check the bass`.
5. Press `u`, and the comment is gone.

## Reference

### Keys

| Keys | Effect |
| --- | --- |
| `Enter` | on a comments clip in the arrange view, asks for the words of a comment and adds it at the cursor's beat |
| `K` | on a comments clip, says how many comments it has and the first one |

### Commands

| Command | Effect |
| --- | --- |
| `:comments.add <words>` | adds a comment with the words at the cursor, on the comments clip under the cursor. One undo step |

### Kinds

| Kind | What it is |
| --- | --- |
| clip `comments` | a clip that holds comments, each with its beat from the start of the clip and its words |
| part `comments` | a part whose clips are comments clips: `m` in insert mode and `:clip.add` make them |

## About

A comments clip keeps its comments as the data of its kind, in the project. Without the extension, the clip keeps its comments, the arrange view shows it as `?comments` with its name, and `K` says that no extension here defines its kind. You can still move, copy and delete it.
