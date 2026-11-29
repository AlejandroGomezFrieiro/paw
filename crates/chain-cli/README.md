# The chain command

`chain` checks, lints and formats files of the chain language, the text form of the graph of one part and of the chain of devices on each strip. It knows no host and needs no host to run. The kinds of device, split and modulator, with their parameters, come from the schema of the host that you give it. All of the language is in the crate [chain-syntax](../chain-syntax/README.md), so `chain`, the language server [chain-lsp](../chain-lsp/README.md) and paw give the same diagnostics.

## Use it

```text
chain check vocal.chain --schema schema.json
chain lint vocal.chain --schema schema.json --json
chain fmt vocal.chain --check --schema-command "paw chain schema"
```

| Verb | What it does |
| --- | --- |
| `check <file>` | Prints each error: a line that does not parse, or a kind, a parameter or a value that the schema does not take. It ends with code 1 when the file has an error. |
| `lint <file>` | Prints each error, warning and hint, with the lints of the language. It ends with code 1 when the file has an error or a warning. |
| `fmt <file> [--check]` | Prints the file in its one layout. With `--check`, it prints nothing and ends with code 1 when the file is not in that layout. |

`-` in place of a file reads the standard input. Each verb takes these options:

| Option | Effect |
| --- | --- |
| `--schema <file>` | The [schema](https://github.com/AlejandroGomezFrieiro/custom_daw/blob/main/docs/reference/chain-schema.md) of the host, as a JSON file. |
| `--schema-command <command>` | A program and its arguments, in one word, that prints the schema, for example `"paw chain schema"`. |
| `--json` | Prints the result as one JSON object, with the `diagnostics` of the file: each with `line`, `column`, `end_line`, `end_column`, `code`, `severity`, `message` and, when the lint has one, a `fix` with its `title` and `edits`. |

Without `--schema` or `--schema-command`, `chain` reads the file that `$CHAIN_SCHEMA` names. With no schema at all, it says so and ends with code 2.

A line prints as a compiler prints it: `vocal.chain:2:12: error E203: ...`. The [reference page](https://github.com/AlejandroGomezFrieiro/custom_daw/blob/main/docs/reference/chain-language.md) of the language gives each code and each lint.

## What stays in the host

`chain` reads only the text and the schema. Running the checks of a `checks` block needs the devices of the host, and applying a text needs its project. In paw, `paw chain test` and `paw chain apply` do these.

## Install it

With Nix, run `nix build github:AlejandroGomezFrieiro/custom_daw#chain`. With cargo, run `cargo install --path crates/chain-cli` in a checkout of the repository.
