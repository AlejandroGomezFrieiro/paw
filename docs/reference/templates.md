# Templates

<!-- tags: templates :template -->

A template is something you saved under a name so that you can make it again in any project: a part with its devices and levels, a group with every part in it, or the devices of a part as a rack. [How to make and use part templates](../how-to/use-part-templates.md) shows the steps.

## Keys

The keys are on the local leader of the arrange view.

| Keys | Command | Effect |
| --- | --- | --- |
| `\Ti` | `:template.insert` | Makes a copy of a template: a part or a group goes below the cursor part, and a rack goes onto the end of the devices of the cursor part. You choose from a list with a preview of each file, and the cursor goes to what was made. One `u` takes it back. |
| `\Ts` | `:template.save` | Saves the cursor part as a part template. On the part of a group, it saves the group with every part in it. |
| `\Tr` | `:template.save kind=rack` | Saves the devices of the cursor part as a rack template. |

## Commands

| Command | Effect |
| --- | --- |
| `:template` | Lists the templates of each kind, with the layer that each one comes from. |
| `:template.save [words] [name]` | Saves the cursor part as a template. Without a name, paw asks for one. If you already have a template of that name, paw asks before it replaces it. |
| `:template.insert [words] [name]` | Makes a copy of a template. Some of the name is enough when one template alone has it. Without a name, you choose from a list. |
| `:template.keep [words] [name]` | Saves a template of paw, of an extension, of the project or one that an extension made for the cursor part as a template of your own. |
| `:template.delete [words] [name]` | Deletes one of your templates (the file goes to the trash) or a template of the project (`u` takes it back). paw does not delete the templates of paw or of an extension. |

The words come before the name:

| Word | Effect |
| --- | --- |
| `kind=` | The kind of template: `part` (the default of `:template.save`), `rack`, `export` or a kind of an extension. |
| `content=yes` | Keeps the clips of the part with its shape. Without it, a part template has the devices, the settings and the automation, and no clips. |
| `layer=project` | Saves into the project, so the template goes with the song. Without it, paw saves into your own folder. |

A name that a file cannot hold, such as `Bass/Sub`, is kept as `Bass_Sub`, and the message tells you.

## Kinds

| Kind | File | What it holds |
| --- | --- | --- |
| `part` | `.json` | A part: its name, level, pan, color, input, devices with their parameters and plugin state, automation lanes, and what extensions keep with it. A group holds the part of the group and every part in it. Clips only with `content=yes`. It does not hold the parts that the part played into or sent to, because they belong to the project that the template came from. |
| `rack` | `.chain` | The devices of a part, with their settings, as a text of the [chain language](chain-language.md). |
| `export` | `.json` | A preset of `:export` (see [Export](export.md#presets)). `:export.preset` saves one, and `:export <name>` uses it. |

A project that you made from a template keeps a copy of everything, so it opens and plays when the template is gone.

## Where templates are

paw looks for templates of a kind in four layers, in `templates/<kind>/` of each, and the first layer wins when two have a template of the same name:

1. The project, in `templates/<kind>/` of the project folder.
2. Your own templates, in `~/.local/share/paw/templates/<kind>/` (`$XDG_DATA_HOME/paw/templates/` when `XDG_DATA_HOME` is set), or in the folder that `paw.opt.templates_dir` names.
3. The extensions that are loaded: the folder `templates/<kind>/` of each, and the templates that an extension makes for the cursor part.
4. paw's own templates: the export presets and the racks `vocal`, `drum-bus` and `master-safety`.

A template of a kind that no loaded extension defines stays where it is. `:template` lists it with the extension that it needs, for example `(needs the extension drums)` for a kind `drums.kit`, and paw does not make, replace or delete it until you load that extension.

## Lua

```lua
paw.templates.list("part")                         -- each template, the nearer layer first
local e = paw.templates.find("part", "Lead vocal") -- the one that wins
paw.templates.insert(e)                            -- make a copy at the cursor
paw.templates.save("rack", "Vocal rack")           -- the devices of the cursor part
```

An extension defines a kind of its own with `paw.templates.define(name, spec)`, the same as `paw.kinds.define("template", name, spec)`. Name the kind `<extension>.<word>`, so that paw can tell which extension a template needs.

| Field | Meaning |
| --- | --- |
| `title` | The kind in a few words. |
| `capture(at, opts)` | Gives the data of the thing at `at` (`{ part, view, index }`). `opts.content` is true for `content=yes`. |
| `make(data, at)` | Makes the data again at `at`, and gives `{ part, message }`. Without it, a command of the kind's own uses the templates. |
| `ending` | The ending of its files, `json` when you do not give one. |
| `encode(data, version)`, `decode(text)` | The kind's own file form: `encode` gives the text of a file, and `decode` gives the data and the version that the text holds. Without them, paw writes the data as JSON with its version. paw keeps the files as the kind writes them, and never reads them itself. |
| `version`, `migrate(data, from)` | The version of the data, 1 when you do not give one, and a function that moves data of an older version. paw refuses a file of a newer version. |
| `generate(at)` | Gives templates for the place, `{ { name, data } }`, made when paw lists them. `:template.keep` saves one as your own. |
| `views` | The views where `\Ti` lists the kind. Without it, every view. |
