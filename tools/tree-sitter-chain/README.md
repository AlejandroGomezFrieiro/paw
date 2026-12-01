# The tree-sitter grammar of the chain language

The grammar in this folder is a [tree-sitter](https://tree-sitter.github.io/) grammar of the [chain language](../../docs/reference/chain-language.md), the text form of the graph of one part. An editor that uses tree-sitter, such as Neovim, then colors the roles, the kinds of node, the parameters, the wires and the comments of a `.chain` file with no language server. The grammar reads chain text 1 and chain text 2, and it knows no host, so the colors do not depend on a schema. For the errors and the lints of a file, use [chain-lsp](../../crates/chain-lsp/README.md), which works next to the grammar.

```chain
chain 2 "Violin I"
-- the notes play the synth
strip #1 "Violin I" gain=-3dB
  compressor #4 ratio=3 key=@"Drums/Kick"
"Notes" -> #1
#1 => "Print"
```

## Use it in Neovim

The steps below need Neovim 0.10 or later, the tree-sitter command line (version 0.26 or later), Node.js and a C compiler. Run the commands in this folder. The [dev shell of paw](../../docs/how-to/run-the-tests.md) has the command line and Node.js.

1. Make the parser. Git does not keep the generated C code, so generate it first.

   ```sh
   tree-sitter generate
   mkdir -p ~/.config/nvim/parser
   tree-sitter build --output ~/.config/nvim/parser/chain.so
   ```

2. Copy the colors.

   ```sh
   mkdir -p ~/.config/nvim/queries/chain
   cp queries/highlights.scm ~/.config/nvim/queries/chain/
   ```

3. Put the following lines in your configuration, for example in `~/.config/nvim/init.lua`.

   ```lua
   vim.filetype.add({ extension = { chain = "chain" } })
   vim.api.nvim_create_autocmd("FileType", {
     pattern = "chain",
     callback = function() vim.treesitter.start() end,
   })
   ```

4. Open a file that ends in `.chain`. Neovim colors it, and `:Inspect` on a word shows its group, for example `@property.chain` on `ratio=`.

With the plugin nvim-treesitter, register the folder as the source of the parser in place of step 1 and step 2. Set `install_info.path` to this folder and `install_info.generate` to `true`, and copy `queries/highlights.scm` as step 2 says.

## The colors

The query `queries/highlights.scm` uses the usual group names, so each color scheme already knows them.

| Part of the text | Group |
| --- | --- |
| A comment | `@comment` |
| The words `chain`, `mods`, `checks`, `link` and `keeps`, and a role such as `strip` | `@keyword` |
| The kind of a node, such as `compressor` | `@type` |
| An id such as `#4`, a reference such as `@in`, and the name of a branch | `@label` |
| A parameter such as `ratio=`, a port and the parameter after `#4.` | `@property` |
| An arrow, a comparison and `+-` | `@operator` |
| A lane such as `"Notes"`, an outside end such as `@"Strings/Bus"`, and the definition after `link` | `@string.special` |
| A name and a quoted value | `@string` |
| A number, a unit and a note value such as `1/8.` | `@number` |
| A word as a value, such as `tube` | `@constant` |

## What the grammar does not do

Each line is one node of the tree, and the indent is not in the tree. The grammar gives the kinds of token on a line, which is what colors need, and it leaves the nesting of the nodes to `chain-syntax`. A line that belongs to a node is a sibling of that node, so a tree-sitter query cannot ask for the inserts of one strip. On a role line such as `strip` or `producer`, the kind must be a bare word, because a quoted text there is read as the name.

## Change the grammar

The file `grammar.js` is the grammar. The folder `test/corpus` has one test for each example of the reference page, and `test/highlight` has a file with the colors that each part of the text must get. After a change, run the tests.

```sh
tree-sitter generate
tree-sitter test
```

To write again the expected trees of the corpus after you check the change, run `tree-sitter test --update`. The script `check.sh` also parses each example of the reference page, so it fails when a new example uses a form that the grammar does not read. The check `tree-sitter-chain` of `nix flake check` runs the script.
