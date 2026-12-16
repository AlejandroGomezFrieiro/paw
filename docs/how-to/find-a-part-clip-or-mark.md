# How to find a part, a clip or a mark by name

<!-- tags: find-by-name -->

You can move the cursor to a part, a clip or a mark by its name, and a
part of the name is enough. In a large song, a search by name is faster
than `j` and `k`.

## Find with `/`

1. In the arrange view, press `/`.
2. Type some of the name of a clip or a part, for example `verse`, and
   press `Enter`. The cursor goes to the next clip or part with that
   name.
3. Press `n` to go to the next match, and `N` to go to the match before.

To find the next clip with the same name as the clip under the cursor,
press `*`.

## Choose from a list

| To find | Keys |
| --- | --- |
| a part | `<Space>ft` |
| a clip | `<Space>fc` |
| a mark | `<Space>f'` |
| a region | `<Space>fr` |

1. Press the keys, and a list opens with a preview on the right.
2. Type a part of the name, and the list shows only the lines that match.
3. Select the line and press `Enter`, and the cursor goes there.

## Go to a mark

- Press `]'` to go to the next mark, and `['` to go to the mark before.
- Type `:mark.goto Outro` to go to a mark by its name.

To name a place, press `m` and then `Enter`, type its name, for example
`Intro`, and press `Enter`. To come back to a place with one key, give
it a letter: press `ma` on it, and later `'a` takes the cursor there.

## See also

- [How to search the project](search-the-project.md): notes, lyrics, and queries.
- [Marks and regions](../reference/marks.md)
- [Pickers](../reference/pickers.md): the keys inside a list.
