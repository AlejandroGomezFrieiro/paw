# chain-lsp

chain-lsp is a language server for the chain language, which is a text form of the graph of one part: its strips, buses, sends and producers, the wires between them, and the chain of devices on each strip. It works in any editor that speaks the Language Server Protocol, and it knows no host. The kinds of stream, device, split, modulator and producer, with their parameters and ports, come from the schema that you give it. All of the language is in the crate [chain-syntax](../chain-syntax/README.md), so the server and the other tools of the language give the same diagnostics.

```text
chain 2 "Gtr"
strip #1 "Gtr"
  eq #2 hp=90Hz lp=9kHz
  compressor #5 ratio=4 threshold=-20dB key=@2
"Gtr DI" -> #1
#1 -> @"Guitars/Bus"
```

## What the server does

- **Diagnostics.** Each time a text opens or changes, the server sends the errors of the grammar and, with a schema, the errors of the check and the warnings and hints of the lints: an unknown kind or parameter, a value of the wrong type, unit or range, and the other codes of the [reference page](https://github.com/AlejandroGomezFrieiro/custom_daw/blob/main/docs/reference/chain-language.md).
- **Fixes.** A lint with a fix is a quick fix (a code action) on its line: for example, a field at its default value goes, and a layer of two equal branches gets -6 dB on each.
- **Formatting.** The server writes the text in its one layout, with the fields in the order of the schema and no field at its default. It keeps the comments, and it leaves a text with an error as it is.
- **Completion.** At the start of a line, the server offers the kinds of the schema, or the roles of a node line at the top level of a part. After a kind, it offers the parameters that the line does not have yet, and after `=`, the choices of a parameter or `on` and `off`. After an arrow, and in an outside end `@"`, it offers the lanes and outside ends of the context.
- **Hover.** On a kind, the server shows its parameters. On a parameter, it shows the type, the unit, the range and the default. On a port of a wire, it shows its stream.
- **Go to definition.** From a reference `@5` or a link target `#5.ratio`, the server goes to the line with `#5`. From `link "Glue"` on a linked rack, it opens the file `Glue.chain` of the first folder of definitions that has it (see below).

## Install it

With Nix, run `nix build github:AlejandroGomezFrieiro/custom_daw#chain-lsp`. With cargo, run `cargo install --path crates/chain-lsp` in a checkout of the repository.

## Give it the schema of your host

The server reads the [schema](https://github.com/AlejandroGomezFrieiro/custom_daw/blob/main/docs/reference/chain-schema.md) of the host from the first of these places that you give:

1. the `initializationOptions` of the editor, as `schema` (the JSON itself, as an object or as text), `schemaPath` (a file) or `schemaCommand` (a program and its arguments, as a list)
2. the command line, as `--schema <file>` or `--schema-command <program> [args...]`

```json
{ "schemaPath": "/path/to/schema.json" }
```

paw prints its schema with `paw chain schema`, so `chain-lsp --schema-command paw chain schema` checks against the devices that paw has. Without a schema, the server says so in a message and checks only the grammar.

A host can also give the context of the part, as `chainContext` in the `initializationOptions` or with the notification `chain/context`. The context names the lanes of the part and the lanes and nodes of other parts, as the [schema page](https://github.com/AlejandroGomezFrieiro/custom_daw/blob/main/docs/reference/chain-schema.md#the-context) says. With a context, the server checks the streams of the lanes and offers them in completion. Without one, a lane gives the warning `W302`. A new context checks each open text again.

The params `{ "uri": ..., "context": ... }` give the context of one text only, and that context takes the place of the context of the other texts for it. A `context` of `null` removes it.

## Give it the folders of the linked racks

A linked rack names its definition with `link "Name"`, and the definition is a file `Name.chain` in a folder of the host. For paw, the folders are `templates/rack` of the project, then `templates/rack` of your own templates. Give the folders, the nearest first, as `linkFolders` in the `initializationOptions` (a list) or with `--link-folder <dir>` once for each folder. The `initializationOptions` come first.

```json
{ "linkFolders": ["templates/rack", "/home/me/.local/share/paw/templates/rack"] }
```

The server looks for a relative folder in the folder of the text and in each folder above it, so `templates/rack` finds the project that holds the file of a part. An absolute folder is used as it is. The server can't open a definition that only lives inside the host, such as a rack template that comes with paw.

## Use it

- [How to check chain files in Neovim or another editor](https://github.com/AlejandroGomezFrieiro/custom_daw/blob/main/docs/how-to/check-chain-files-in-another-editor.md)
- In paw, the extension [chainlsp](https://github.com/AlejandroGomezFrieiro/custom_daw/blob/main/extensions/chainlsp/README.md) starts the server with paw's schema.

The crate comes from [paw](https://github.com/AlejandroGomezFrieiro/custom_daw), a personal audio workstation. It depends on no other crate of paw.

## License

The crate is under the MIT license or the Apache License 2.0, at your choice: see `LICENSE-MIT` and `LICENSE-APACHE`.
