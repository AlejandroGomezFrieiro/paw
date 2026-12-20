# Templates

<!-- tags: templates :template -->

A template is something you saved under a name so that you can make it again in any project: a part with its devices and levels, a group with every part in it, the devices of a part as a rack, a whole song as a starting point, or an automation lane. [How to make and use part templates](../how-to/use-part-templates.md) shows the steps.

## Keys

The keys are on the local leader of the arrange view. The devices view has its own keys of racks, which add after the cursor there (see [Racks](devices-view.md#racks)).

| Keys | Command | Effect |
| --- | --- | --- |
| `\Ti` | `:template.insert` | Makes a copy of a template: a part or a group goes below the cursor part, and a rack goes onto the end of the devices of the cursor part, as a rack with the name of the template. You choose from a list with a preview of each file, and the cursor goes to what was made. One `u` takes it back. |
| `\Ts` | `:template.save` | Saves the cursor part as a part template. On the part of a group, it saves the group with every part in it. |
| `\Tr` | `:template.save kind=rack` | Saves the devices of the cursor part as a rack template. |
| `\Tl` | `:template.link` | Adds a linked rack from a rack template to the end of the devices of the cursor part. You choose from a list. See [Linked templates](#linked-templates). One `u` takes it back. |
| `\Tu` | `:template.unlink` | Makes the linked rack of the cursor part a plain copy. It keeps its devices and their settings, and later changes of the template do not reach it. |
| `\Tp` | `:template.pull` | Takes the template of the linked rack of the cursor part again from your own templates or from paw's, so that each linked rack of it in the song follows. |

## Commands

| Command | Effect |
| --- | --- |
| `:template` | Lists the templates of each kind, with the layer that each one comes from. |
| `:template.save [words] [name]` | Saves the cursor part as a template. Without a name, paw asks for one. If you already have a template of that name, paw asks before it replaces it, and `y` replaces it. Another key saves nothing. |
| `:template.insert [words] [name]` | Makes a copy of a template. Some of the name is enough when one template alone has it. Without a name, you choose from a list. |
| `:template.keep [words] [name]` | Saves a template of paw, of an extension, of the project or one that an extension made for the cursor part as a template of your own. |
| `:template.delete [words] [name]` | Deletes one of your templates (the file goes to the trash) or a template of the project (`u` takes it back). It takes the whole name only, so that `:template.delete Bas` does not delete `Bass`. paw does not delete the templates of paw or of an extension. |
| `:template.link [words] [name]` | Adds a linked instance of a template at the cursor part. Some of the name is enough when one template alone has it. Without a name, you choose from a list of the templates that can link. |
| `:template.unlink` | Makes the linked instance at the cursor part a plain copy. A part with none says so. |
| `:template.update` | Makes the definition of the linked instance at the cursor part what the instance is now. Each other linked instance of it follows, and keeps its own overrides. Your own template outside the project stays as it is. |
| `:template.pull [name]` | Takes the template of a definition again from the layers outside the project: your own folder, an extension, or paw. Each linked instance follows, and keeps its own overrides. Without a name, it takes the definition of the linked instance at the cursor part. |

The words come before the name:

| Word | Effect |
| --- | --- |
| `kind=` | The kind of template: `part` (the default of `:template.save`), `rack`, `project`, `lane`, `export` or a kind of an extension. |
| `content=yes` | Keeps the content with the shape: the clips of a part or of a song, the marks and regions of a song, the points of a lane. Without it, a part template has the devices, the settings and the automation, and no clips. |
| `layer=project` | Saves into the project, so the template goes with the song. Without it, paw saves into your own folder. |

A name that a file cannot hold, such as `Bass/Sub`, is kept as `Bass_Sub`, and the message tells you.

## Kinds

| Kind | File | What it holds |
| --- | --- | --- |
| `part` | `.json` | A part: its name, level, pan, color, input, devices with their parameters and plugin state, the splits and racks of its chain, automation lanes, and what extensions keep with it. A group holds the part of the group and every part in it. Clips only with `content=yes`. It does not hold the parts that the part played into or sent to, because they belong to the project that the template came from. |
| `rack` | `.chain` | The devices of a part, or the rack at the cursor of the devices view, with their settings and the macros and modulators of the rack, as a text of the [chain language](chain-language.md). A node keeps its `#id` only when a macro moves it, and a copy links each macro to the new node in the same place. A copy is a rack with the name of the template. A device line can name a key, a part that the device listens to, as in `compressor -- key Kick` (see [Racks](devices-view.md#racks)). |
| `export` | `.json` | A preset of `:export` (see [Export](export.md#presets)). `:export.preset` saves one, and `:export <name>` uses it. |
| `project` | `.json` | A song: its tempo, time signature and key, and each part at the top with the parts of each group, as a part template holds them. Clips, marks and regions only with `content=yes`. `:template.insert kind=project` makes it in an empty song only, so start one with `:new` first. |
| `lane` | `.json` | An automation lane of the cursor part: what it moves (the volume, the pan, or a parameter or the state of a device, by the kind of the device) and the states of a state lane. Points only with `content=yes`. Put the cursor on the row of the lane to save it. Insert it on a part that has a device of that kind. A lane of a macro is not kept. |

A project that you made from a template keeps a copy of everything, so it opens and plays when the template is gone.

## Linked templates

A linked rack follows its template. When you add a rack with `\Tl`, paw copies the rack template into `templates/rack/` of the project, as the definition, and puts a linked rack on the end of the devices of the cursor part. Each `\Tl` of the same name in the song adds one more linked rack of that definition, and the message says that it uses the definition in the project.

The name binds a linked rack to its template. When the project loses its template of the rack, for example after `:template.delete`, the linked racks stay linked, `\Tu` still works on them, and the next `\Tl` of that name writes the template of the project again from the rack of the song.

The song keeps the definition and the linked racks, so it opens and plays when your own template is gone. A template with an error, such as a device that paw does not know, changes nothing: the message gives its line.

- A change that you make to one linked rack stays on that rack. paw calls such a value an override.
- `:template.update` makes the definition what the linked rack at the cursor is now. The other linked racks follow, and each keeps its overrides.
- `\Tp` takes your own template of the same name again, for example after you saved a newer rack with `:template.save kind=rack`. Each linked rack follows. paw matches the devices of the new template to the old ones by their order and kind: the first gain to the first gain, the second to the second. A device in the place of a device of the same kind keeps its overrides, and a value that the rack changed keeps the rack's value. So when the new template puts the devices in another order, or drops a device before others of the same kind, the devices after that place lose their overrides.
- `\Tu` makes the linked rack at the cursor a plain copy.
- `K` on the part names its linked template, where the definition is, and the overrides, for example `linked  rack template “Glue”: the definition is in the project, from user; overrides gain gain`.
- The devices view shows `≡` after the name of a linked rack.
- The text of the part graph, in the graph view or from `:graph.export`, writes `link "Glue"` on a linked rack and `keeps` on each line with an override, as the [chain language](chain-language.md#linked) describes. When you apply the text, a `keeps` that you add or remove changes the overrides, and a `link` that you delete makes the rack a plain copy.

Only rack templates link. A part, a project or a lane template makes a copy.

## Where templates are

paw looks for templates of a kind in four layers, in `templates/<kind>/` of each, and the first layer wins when two have a template of the same name:

1. The project, in `templates/<kind>/` of the project folder.
2. Your own templates, in `~/.local/share/paw/templates/<kind>/` (`$XDG_DATA_HOME/paw/templates/` when `XDG_DATA_HOME` is set), or in the folder that `paw.opt.templates_dir` names.
3. The extensions that are loaded: the folder `templates/<kind>/` of each, and the templates that an extension makes for the cursor part.
4. paw's own templates: the export presets and the racks `vocal`, `drum-bus`, `master-safety`, `Parallel crush`, `Metal guitar bus`, `Drum bus smash`, `Scream vocal` and `Bass split`.

A save into your own folder of a name that the project has a template of says so, because the project's template comes first in that song.

The folders `group/` and `fx/` of the templates extension of older versions of paw show in `:template` with `(no kind)`. Save those templates again with `\Ts` and `\Tr`.

A template of a kind that no loaded extension defines stays where it is. `:template` lists it with the extension that it needs, for example `(needs the extension drums)` for a kind `drums.kit`, and paw does not make, replace or delete it until you load that extension.

## Lua

```lua
paw.templates.list("part")                         -- each template, the nearer layer first
local e = paw.templates.find("part", "Lead vocal") -- the one that wins
paw.templates.insert(e)                            -- make a copy at the cursor
paw.templates.save("rack", "Vocal rack")           -- the devices of the cursor part
```

`paw.templates.share(kind, name, from, to)` links a thing of the song: when the thing at `from` follows no definition, it becomes the first instance of the definition `name`, and a linked instance goes at `to`, in one undo step. `:chain.link` uses it.

An extension defines a kind of its own with `paw.templates.define(name, spec)`, the same as `paw.kinds.define("template", name, spec)`. Name the kind `<extension>.<word>`, so that paw can tell which extension a template needs.

| Field | Meaning |
| --- | --- |
| `title` | The kind in a few words. |
| `capture(at, opts)` | Gives the data of the thing at `at` (`{ part, view, index, lane, node, place, keys }`: `node` is a split of the devices view, `place` is where the devices view adds, and `keys` gives the part name of each key of a rack, empty for none). `opts.content` is true for `content=yes`. |
| `make(data, at)` | Makes the data again at `at`, and gives `{ part, message }`. Without it, a command of the kind's own uses the templates. |
| `ending` | The ending of its files, `json` when you do not give one. |
| `encode(data, version, name)`, `decode(text)` | The kind's own file form: `encode` gives the text of a file of the template `name`, and `decode` gives the data and the version that the text holds. Without them, paw writes the data as JSON with its version. paw keeps the files as the kind writes them, and never reads them itself. |
| `version`, `migrate(data, from)` | The version of the data, 1 when you do not give one, and a function that moves data of an older version. paw refuses a file of a newer version. |
| `generate(at)` | Gives templates for the place, `{ { name, data } }`, made when paw lists them. `:template.keep` saves one as your own. |
| `views` | The views where `\Ti` lists the kind. Without it, every view. |
| `link` | How the kind keeps linked instances: `make(data, at, name)` makes one, `at(at)` gives those at a place as `{ name, part, id, overrides }`, `push(instance)` makes the definition what the instance is and gives its data, `pull(name, data)` gives the definition new data and the count of instances, and `unlink(instance)` makes a plain copy, and `held(name)` gives the data of the definition that the song holds of that name, or nil, and `define(at, name)` makes the thing at `at.node` the first instance of a new definition. Without `link`, the kind makes copies only. |
