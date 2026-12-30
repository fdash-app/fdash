# Writing fdash plugins

A plugin adds commands, file types, viewers, archive formats and long-running tasks to fdash
without changing fdash. It is a folder with a `manifest.json`, optional server code (one ES module
built with `@fdash-app/plugin-sdk`, or a WebAssembly component) and optional HTML pages. This guide goes from an empty folder to an
installed plugin and then describes every part. It matches plugin API 0.7.2.

Plugins run in their own processes and never change files themselves: they return plans that fdash
previews, checks and runs. Process isolation is not a security sandbox, so fdash installs only
plugins its owner trusts (brief 8.8).

## Contents

- [From zero to an installed plugin](#from-zero-to-an-installed-plugin)
- [Where plugin code runs](#where-plugin-code-runs)
- [The package](#the-package)
- [Manifest reference](#manifest-reference)
- [Capabilities](#capabilities)
- [Server code](#server-code)
- [Commands and actions](#commands-and-actions)
- [Columns](#columns)
- [Tasks](#tasks)
- [Plans and plan operations](#plans-and-plan-operations)
- [Plugin operations and the download role](#plugin-operations-and-the-download-role)
- [VFS providers](#vfs-providers)
- [HTTP and the network allowlist](#http-and-the-network-allowlist)
- [Viewers and frame pages](#viewers-and-frame-pages)
- [Pages in tabs](#pages-in-tabs)
- [Described screens](#described-screens)
- [WebAssembly plugins](#webassembly-plugins)
- [Testing with the harness](#testing-with-the-harness)
- [Building, packaging and installing](#building-packaging-and-installing)
- [Versioning and compatibility](#versioning-and-compatibility)
- [Not available yet](#not-available-yet)

## From zero to an installed plugin

1. Copy `templates/plugin` from the fdash repository to a folder of your own. It holds a working
   plugin, "Word count": a command, a task that returns a report and a viewer page.
2. In its `package.json`, set the SDK dependency to the version you build against:
   `"@fdash-app/plugin-sdk": "^0.7.1"` (inside the fdash repository it reads `workspace:^`).
3. Choose a plugin id (lower case letters, digits and `-`, at most 64 characters) and replace
   `word-count` with it in `manifest.json`, in the command and viewer ids and in `src/`.
4. Install and check: `npm install`, `npm test` (the contract test), `npm run typecheck`.
5. Build and pack: `npm run build`, then `npm run package`, which writes
   `<id>-<version>.fdplug`.
6. In fdash open the settings, then "Plugins…", choose "Install from file…" and pick the file. fdash
   shows the permissions the manifest asks for and the trust statement; confirm with "Install",
   then restart fdash from the notice. The plugin is active after the restart.

The commands work with pnpm and yarn too. Upgrading is the same with a higher `version`; removing
is on the same page (keep or delete the plugin's data). Install, upgrade and removal take effect
at the next start (brief 8.4); enabling and disabling take effect at once.

## Where plugin code runs

| Code                              | Runs in                                                            | Gets                                                            |
| --------------------------------- | ------------------------------------------------------------------ | --------------------------------------------------------------- |
| Manifest                          | read by the server, no code                                        | static contributions: commands, viewers, file types, operations |
| Command handlers, VFS browsing    | the plugin host, one Node process per plugin, started on first use | a 5 s budget per call; stopped after 5 idle minutes             |
| Tasks                             | a sandbox process of a job worker (`pluginTask` job)               | read-only files, HTTP to allowlisted hosts, progress, questions |
| Operations, copying out of mounts | a sandbox process of a job worker (`plan` job)                     | its inputs as streams, its declared outputs as streams          |
| Pages (viewers)                   | a sandboxed iframe in the browser (`sandbox="allow-scripts"`)      | messages to fdash through `@fdash-app/plugin-sdk/web` only      |

The host and the sandboxes run under the Node permission model: read access to the plugin's own
folder, no writes, no network, no child processes. "No network" holds whatever the manifest's
`permissions.network` lists: a task reaches those hosts only through `t.http`, whose requests its
job worker makes. Each process also runs under a heap limit (`plugins.maxHeapMegabytes` in
`fdash.toml`, default 256 MiB); a plugin that allocates past it ends as crashed (a host counts a
failure, a task or operation fails its job). WebAssembly linear memory is not part of that limit; fdash
limits it for a WebAssembly plugin with `plugins.maxWasmMegabytes` (default 512 MiB).
A plugin host whose resident memory (heap, WebAssembly memory and buffers together) is above
`plugins.recycleAboveMegabytes` (default 600 MiB) once its calls have ended is stopped and started
afresh before the next call, never during one; this is not counted as a failure.
A plugin reads files only through fdash and writes only by returning plans or through an
operation's declared outputs. A WebAssembly plugin
runs in the same processes with the same limits (see [WebAssembly plugins](#webassembly-plugins)).

### What a plugin's process can do

The limits above are Node's permission model, and Node calls it a seat belt, not a boundary against
hostile code. A JavaScript plugin runs with the rights of the user fdash runs as, so **install only
plugins you trust**.

- Node: plugins need Node 26.15.0 or newer. On an older one, whose permission model has known gaps, the host loads
  no plugin and says so.
- SQLite: there is no `node:sqlite` in a plugin's process, not even for a database in memory
  (`ERR_UNKNOWN_BUILTIN_MODULE`). Until Node 26.15.1 it opened any file past the permission model. Keep data with
  `ctx.kv` instead.
- What the permission model does not cover, fdash takes away before a plugin is loaded; a call throws an error
  with the code `ERR_ACCESS_DENIED`:
  - signals: `process.kill` and what lies under it (`process._kill`, `process._debugProcess`), and
    `os.setPriority`. `process.exit` still ends the plugin's own process;
  - `v8.setFlagsFromString`, because some flags make V8 write files wherever they say;
  - `process.binding` and `process._linkedBinding`, which lead to Node's own native modules and to those somebody
    linked into the Node that runs plugins.

  This is hardening inside the JavaScript realm the plugin shares with its host, no security boundary: it stops a
  plugin that tries, not one that finds a flaw in Node or V8.
- A worker thread has a `process` of its own, with all of these but the V8 flags, so no plugin may start one
  (Node's `--allow-worker` is given to none).
- A link inside a plugin's folder is followed when the plugin reads it, wherever it leads. A plugin cannot
  create one, and fdash refuses packages with links, so only a link you put there yourself matters.
- A WebAssembly plugin has none of these calls: it reaches only what it imports, the host interfaces of
  `fdash:plugin`.

## The package

```
<id>/
  manifest.json
  dist/server.js     server code, one ES module (manifest entry.server), the SDK bundled in
  dist/plugin.wasm   or server code as a WebAssembly component (entry.runtime "wasm")
  dist/ui/           built pages (manifest viewers[].page, pages[].page)
  icons/             SVG icons named by the manifest
  assets/            anything else the plugin reads from its folder
  README.md
  LICENSE
```

A `.fdplug` file is a zip of this folder (the manifest may also sit at the top of the zip). fdash goes by the content:
a file with another name, such as `.zip`, installs as well.
fdash accepts at most 64 MiB, 10,000 entries and 256 MiB unpacked; no links, no encryption, no
Zip64. Paths in the manifest are relative to the folder, use `/`, and may not contain `..`.

## Manifest reference

Every field of `manifest.json`. The schema is `PluginManifestSchema` in `@fdash-app/contracts`
(`packages/contracts/src/plugins/manifest.ts`); a test keeps this table equal to it. Unknown
fields are refused unless their name starts with `x-`. "Required: yes" means the field has no
default; arrays default to empty.

| Field                                              | Required | Meaning                                                                                                                                                                                                                                            |
| -------------------------------------------------- | -------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `manifestVersion`                                  |          | Format of the manifest, `1` (default). A newer format than fdash knows is refused with a clear message.                                                                                                                                            |
| `id`                                               | yes      | Plugin id: `^[a-z0-9][a-z0-9-]{0,63}$`. Also the folder name and the prefix of contribution ids. Built-in ids cannot be installed.                                                                                                                 |
| `name`                                             | yes      | Name shown in fdash.                                                                                                                                                                                                                               |
| `version`                                          | yes      | Semantic version of the plugin (`1.2.0`). An upgrade needs a different version.                                                                                                                                                                    |
| `api`                                              | yes      | Versions of the plugin API the plugin works with, as an npm range (`^0.7.2`, `>=0.7.2 <0.9.0`). Checked at install and at every start.                                                                                                             |
| `description`                                      |          | One or two sentences, shown on the plugins page and in the install dialog.                                                                                                                                                                         |
| `entry`                                            |          | Server code.                                                                                                                                                                                                                                       |
| `entry.server`                                     |          | The server module, relative (`dist/server.js`); `.js`, `.mjs` or `.wasm`. Without it the plugin is declarative only.                                                                                                                               |
| `entry.runtime`                                    |          | `js` (default) or `wasm` (a WebAssembly component, see [WebAssembly plugins](#webassembly-plugins)).                                                                                                                                               |
| `capabilities`                                     |          | What the plugin needs from fdash ([Capabilities](#capabilities)).                                                                                                                                                                                  |
| `capabilities.requires`                            |          | Capabilities it cannot work without; a plugin missing one is not started and shows why.                                                                                                                                                            |
| `capabilities.uses`                                |          | Capabilities it uses when fdash offers them.                                                                                                                                                                                                       |
| `activation`                                       |          | Events that start the plugin host: `onCommand:<id>`, `onColumn:<id>`, `onVfsProvider:<id>`, `onRendition:<id>`. Informative: any call starts it.                                                                                                   |
| `permissions`                                      |          | What the owner grants; shown before installing.                                                                                                                                                                                                    |
| `permissions.fs`                                   |          | `none` (default) or `read`: whether tasks and pages may read files.                                                                                                                                                                                |
| `permissions.network`                              |          | Hosts tasks may reach: `api.example.org`, `api.example.org:8443`, `*.example.org` (subdomains only).                                                                                                                                               |
| `permissions.changes`                              |          | `preview` (default) or `direct`: whether the plugin may change files without the preview ([how](#changes-without-the-preview)). The owner can take it back.                                                                                        |
| `contributes`                                      |          | What the plugin adds to fdash.                                                                                                                                                                                                                     |
| `contributes.commands`                             |          | Commands in menus, the palette and the action bar.                                                                                                                                                                                                 |
| `contributes.commands[].id`                        | yes      | `<plugin id>.<name>` (`word-count.count`).                                                                                                                                                                                                         |
| `contributes.commands[].title`                     | yes      | Menu text.                                                                                                                                                                                                                                         |
| `contributes.commands[].shortTitle`                |          | Title inside the category's submenu, where the category's name says the rest ("New", then "Text file"). Everywhere else, and while a variant gives a title, the whole title shows. Since plugin API 0.7.2.                                         |
| `contributes.commands[].placements`                | yes      | At least one of `contextMenu`, `toolbar`, `actionDialog`, `palette`. On phones plugin commands are under More.                                                                                                                                     |
| `contributes.commands[].when`                      |          | When clause: where the command shows ([When clauses](#when-clauses)).                                                                                                                                                                              |
| `contributes.commands[].icon`                      |          | SVG icon in the plugin folder (`icons/count.svg`), sanitised when the plugin loads, drawn in the colour of the text.                                                                                                                               |
| `contributes.commands[].variants`                  |          | Up to 8 alternative titles and icons; the first whose `when` holds wins.                                                                                                                                                                           |
| `contributes.commands[].variants[].when`           | yes      | When clause of the variant.                                                                                                                                                                                                                        |
| `contributes.commands[].variants[].title`          |          | Title while it holds.                                                                                                                                                                                                                              |
| `contributes.commands[].variants[].icon`           |          | Icon while it holds.                                                                                                                                                                                                                               |
| `contributes.commands[].keys`                      |          | Recommended key chords in canonical form (`Ctrl+Alt+F5`: Ctrl, Alt, Shift, Meta, then the key). A letter is the key labelled with it on the user's keyboard. Taken only when free; the user can remap them.                                        |
| `contributes.commands[].category`                  |          | Menu category id shared between plugins (`archive`, `checksum`, `new` or your own); commands of a category share a submenu.                                                                                                                        |
| `contributes.commands[].page`                      |          | Id of one of the plugin's `pages`: the command opens it in a tab, and the server code is not asked.                                                                                                                                                |
| `contributes.categories`                           |          | Titles and icons of your own categories.                                                                                                                                                                                                           |
| `contributes.categories[].id`                      | yes      | Category id (same rule as a plugin id, not prefixed).                                                                                                                                                                                              |
| `contributes.categories[].title`                   | yes      | Submenu title. A well-known category keeps fdash's title.                                                                                                                                                                                          |
| `contributes.categories[].icon`                    |          | SVG icon of the submenu.                                                                                                                                                                                                                           |
| `contributes.columns`                              |          | Columns of the details list, computed by `columns` handlers for the rows shown.                                                                                                                                                                    |
| `contributes.columns[].id`                         | yes      | `<plugin id>.<name>`.                                                                                                                                                                                                                              |
| `contributes.columns[].title`                      | yes      | Column header.                                                                                                                                                                                                                                     |
| `contributes.columns[].type`                       | yes      | `text`, `number`, `date` or `badge`.                                                                                                                                                                                                               |
| `contributes.forms`                                |          | Forms a command opens by id. Declared and validated; not shown yet.                                                                                                                                                                                |
| `contributes.forms[].id`                           | yes      | `<plugin id>.<name>`.                                                                                                                                                                                                                              |
| `contributes.forms[].title`                        | yes      | Form title.                                                                                                                                                                                                                                        |
| `contributes.forms[].schema`                       | yes      | The form as a [form schema](#form-schemas).                                                                                                                                                                                                        |
| `contributes.reports`                              |          | Named report shapes. Declared and validated; tasks return reports inline today.                                                                                                                                                                    |
| `contributes.reports[].id`                         | yes      | `<plugin id>.<name>`.                                                                                                                                                                                                                              |
| `contributes.reports[].title`                      | yes      | Report title.                                                                                                                                                                                                                                      |
| `contributes.reports[].columns`                    | yes      | At least one column.                                                                                                                                                                                                                               |
| `contributes.reports[].columns[].id`               | yes      | Key of the column in each row (`^[A-Za-z_][A-Za-z0-9_]{0,63}$`).                                                                                                                                                                                   |
| `contributes.reports[].columns[].title`            | yes      | Column header.                                                                                                                                                                                                                                     |
| `contributes.reports[].columns[].type`             | yes      | `text`, `number`, `date`, `badge` or `path`.                                                                                                                                                                                                       |
| `contributes.fileTypes`                            |          | File types with icons; ids are shared between plugins, so a viewer can open a type another plugin declares.                                                                                                                                        |
| `contributes.fileTypes[].id`                       | yes      | Type id (`text`, `image`), not prefixed.                                                                                                                                                                                                           |
| `contributes.fileTypes[].title`                    | yes      | Name shown in fdash.                                                                                                                                                                                                                               |
| `contributes.fileTypes[].extensions`               |          | Lower-case extensions with the dot (`.tar.gz` allowed). At least one extension or MIME type.                                                                                                                                                       |
| `contributes.fileTypes[].mimeTypes`                |          | MIME types, `image/*` allowed.                                                                                                                                                                                                                     |
| `contributes.fileTypes[].icon`                     | yes      | SVG icon, drawn as a mask in the colour of files.                                                                                                                                                                                                  |
| `contributes.fileTypes[].badge`                    |          | Up to 4 characters over the icon.                                                                                                                                                                                                                  |
| `contributes.fileTypes[].content`                  |          | Content rules (ADR-0034): what the first 8 KiB of a file look like, for names without an extension or with one several types claim, and when a file is opened or shown in Info (then other types' magic rules too, so a wrong extension is found). |
| `contributes.fileTypes[].content[].magic`          |          | Bytes at offsets that must all match (1 to 8 signatures); exactly one of `magic` and `text`.                                                                                                                                                       |
| `contributes.fileTypes[].content[].magic[].offset` | yes      | Byte offset; the signature must end within the first 8 KiB.                                                                                                                                                                                        |
| `contributes.fileTypes[].content[].magic[].hex`    | yes      | Lower-case hex bytes.                                                                                                                                                                                                                              |
| `contributes.fileTypes[].content[].text`           |          | `true`: matches text (no NUL bytes, almost no control characters).                                                                                                                                                                                 |
| `contributes.fileTypes[].content[].priority`       |          | 0 to 100, default 50: the highest matching rule wins, then the longest magic.                                                                                                                                                                      |
| `contributes.vfsProviders`                         |          | Files opened as read-only folders (archives).                                                                                                                                                                                                      |
| `contributes.vfsProviders[].id`                    | yes      | Provider id, not prefixed (fdash joins it as `<plugin>.<id>`); the key in `definePlugin({ vfsProviders })`.                                                                                                                                        |
| `contributes.vfsProviders[].label`                 | yes      | Name in "Open as".                                                                                                                                                                                                                                 |
| `contributes.vfsProviders[].extensions`            | yes      | Extensions Enter opens.                                                                                                                                                                                                                            |
| `contributes.vfsProviders[].signatures`            |          | Magic bytes; when declared, one must match too. A match with another extension is offered under "Open as".                                                                                                                                         |
| `contributes.vfsProviders[].signatures[].offset`   | yes      | Byte offset, 0 to 65536.                                                                                                                                                                                                                           |
| `contributes.vfsProviders[].signatures[].hex`      | yes      | Lower-case hex bytes (`504b0304`).                                                                                                                                                                                                                 |
| `contributes.operations`                           |          | Work a plan runs as a `pluginOperation` step (pack, unpack).                                                                                                                                                                                       |
| `contributes.operations[].id`                      | yes      | Operation id, not prefixed; the key in `definePlugin({ operations })`.                                                                                                                                                                             |
| `contributes.operations[].title`                   | yes      | Shown in the plan preview and the jobs list.                                                                                                                                                                                                       |
| `contributes.operations[].output`                  | yes      | `file` (each output is one file written exactly) or `directory` (the operation fills a folder).                                                                                                                                                    |
| `contributes.operations[].form`                    |          | Options as a [form schema](#form-schemas).                                                                                                                                                                                                         |
| `contributes.operations[].download`                |          | The download role ([below](#plugin-operations-and-the-download-role)); only with `output: "file"`.                                                                                                                                                 |
| `contributes.operations[].download.label`          | yes      | Format name in "Download as…" (`Zip`).                                                                                                                                                                                                             |
| `contributes.operations[].download.extension`      | yes      | Extension of the downloaded file (`.zip`).                                                                                                                                                                                                         |
| `contributes.operations[].download.mime`           | yes      | Its MIME type.                                                                                                                                                                                                                                     |
| `contributes.viewers`                              |          | What shows a file (F3, "Open with…"): a page or a [described screen](#the-screen-of-a-viewer).                                                                                                                                                     |
| `contributes.viewers[].id`                         | yes      | `<plugin id>.<name>`.                                                                                                                                                                                                                              |
| `contributes.viewers[].title`                      | yes      | Name in "Open with…" and, after the file's, of its page's frame.                                                                                                                                                                                   |
| `contributes.viewers[].page`                       |          | The built HTML page (`dist/ui/index.html`). A viewer has either `page` or `screen`.                                                                                                                                                                |
| `contributes.viewers[].screen`                     |          | The id of one of `contributes.screens`. It needs `permissions.fs: "read"`, and no command may open it.                                                                                                                                             |
| `contributes.viewers[].reads`                      |          | What the `screen` reads of the file: `text`. A hint for speed only; without it, or with a wrong one, everything works the same.                                                                                                                    |
| `contributes.viewers[].fileTypes`                  |          | File type ids it opens. Declare them: a file whose content tells another type than its name opens in the viewers of that type (without them, a viewer counts for the types its extensions belong to alone).                                        |
| `contributes.viewers[].extensions`                 |          | Extensions it opens.                                                                                                                                                                                                                               |
| `contributes.viewers[].mimeTypes`                  |          | MIME types it opens, `text/*` allowed.                                                                                                                                                                                                             |
| `contributes.viewers[].mobile`                     |          | Whether the page works on touch screens; `false` hides it on phones. A `page` needs it, a `screen` takes none: it works everywhere.                                                                                                                |
| `contributes.viewers[].shortcuts`                  |          | The shortcuts of its page, at most 100 ([Shortcuts](#shortcuts)). Those of a `screen` stand at the screen.                                                                                                                                         |
| `contributes.viewers[].shortcuts[].id`             | yes      | The name that the code uses: letters and digits. `undo`, `redo` and `done` are fdash's.                                                                                                                                                            |
| `contributes.viewers[].shortcuts[].title`          | yes      | What the settings call it.                                                                                                                                                                                                                         |
| `contributes.viewers[].shortcuts[].keys`           |          | The keys it begins with; without them the user sets some, or it has none.                                                                                                                                                                          |
| `contributes.editors`                              |          | What edits a file (F4, "Open with…"), always a [described screen](#the-screen-of-an-editor). Since plugin API 0.7.2.                                                                                                                               |
| `contributes.editors[].id`                         | yes      | `<plugin id>.<name>`, not one that a viewer has.                                                                                                                                                                                                   |
| `contributes.editors[].title`                      | yes      | Name in "Open with…".                                                                                                                                                                                                                              |
| `contributes.editors[].screen`                     | yes      | The id of one of `contributes.screens`. It needs `permissions.fs: "read"`, and no command may open it.                                                                                                                                             |
| `contributes.editors[].reads`                      |          | As of a viewer.                                                                                                                                                                                                                                    |
| `contributes.editors[].fileTypes`                  |          | File type ids it opens, as of a viewer.                                                                                                                                                                                                            |
| `contributes.editors[].extensions`                 |          | Extensions it opens.                                                                                                                                                                                                                               |
| `contributes.editors[].mimeTypes`                  |          | MIME types it opens, `text/*` allowed.                                                                                                                                                                                                             |
| `contributes.pages`                                |          | Pages that open in tabs of their own ([Pages in tabs](#pages-in-tabs)). They need the capability `frame.tab`.                                                                                                                                      |
| `contributes.pages[].id`                           | yes      | `<plugin id>.<name>`.                                                                                                                                                                                                                              |
| `contributes.pages[].title`                        | yes      | The name of the tab and of the page's frame.                                                                                                                                                                                                       |
| `contributes.pages[].page`                         | yes      | The built HTML page, in a folder of its own (`dist/ui/index.html`).                                                                                                                                                                                |
| `contributes.pages[].mobile`                       | yes      | Whether the page works on touch screens; `false` disables its commands there.                                                                                                                                                                      |
| `contributes.pages[].shortcuts`                    |          | The shortcuts of its page, at most 100 ([Shortcuts](#shortcuts)).                                                                                                                                                                                  |
| `contributes.pages[].shortcuts[].id`               | yes      | The name that the code uses: letters and digits. `undo`, `redo` and `done` are fdash's.                                                                                                                                                            |
| `contributes.pages[].shortcuts[].title`            | yes      | What the settings call it.                                                                                                                                                                                                                         |
| `contributes.pages[].shortcuts[].keys`             |          | The keys it begins with; without them the user sets some, or it has none.                                                                                                                                                                          |
| `contributes.screens`                              |          | Screens that fdash draws from a description ([Described screens](#described-screens)). They need the capability `screens`.                                                                                                                         |
| `contributes.screens[].id`                         | yes      | `<plugin id>.<name>`; a command opens it with `page`.                                                                                                                                                                                              |
| `contributes.screens[].title`                      | yes      | The name of the tab.                                                                                                                                                                                                                               |
| `contributes.screens[].shortcuts`                  |          | Its shortcuts, at most 100 ([Shortcuts](#shortcuts)).                                                                                                                                                                                              |
| `contributes.screens[].shortcuts[].id`             | yes      | The name that the code uses: letters and digits. `undo`, `redo` and `done` are fdash's.                                                                                                                                                            |
| `contributes.screens[].shortcuts[].title`          | yes      | What the settings call it.                                                                                                                                                                                                                         |
| `contributes.screens[].shortcuts[].keys`           |          | The keys it begins with; without them the user sets some, or it has none.                                                                                                                                                                          |
| `contributes.renditions`                           |          | Smaller images of files (thumbnails, previews; capability `renditions`, ADR-0034), made by `renditions` handlers.                                                                                                                                  |
| `contributes.renditions[].id`                      | yes      | Rendition id, not prefixed; the key in `definePlugin({ renditions })`.                                                                                                                                                                             |
| `contributes.renditions[].fileTypes`               |          | File type ids it renders (a type found by content counts too).                                                                                                                                                                                     |
| `contributes.renditions[].extensions`              |          | Extensions it renders.                                                                                                                                                                                                                             |
| `contributes.settings`                             |          | The plugin's settings as a [form schema](#form-schemas); `secret` strings are never sent back to the browser.                                                                                                                                      |

After the schema, fdash checks what relates fields to each other: contribution ids carry the
plugin id, ids are unique, the `api` range includes a version fdash implements, the required
capabilities are offered, every file the manifest names exists, an SVG icon is at most 8 KiB and safe after sanitising, and
when clauses parse. A plugin failing a check is listed as failed with the reason.

### Form schemas

Forms and settings are a JSON Schema subset: `{ "type": "object", "properties": { ... },
"required": [...] }` whose properties are `string` (with `enum`, `minLength`, `maxLength`,
`secret`), `number` or `integer` (`minimum`, `maximum`), `boolean`, or an `array` of strings (with
an optional `enum` of items); each with `title`, `description` and `default`. A string `enum`
may have `enumTitles`, the text shown for each value in the same order, so the stored value stays a
stable name (`medium`) while the form says "Medium". Nothing else
(nested objects, `$ref`, conditions) is accepted, so fdash can render and validate every form.

In the form that a command opens with `actions.openForm`, a `string` may also have `"format": "entryName"`: the
name of a new entry in the folder the command was run in (since plugin API 0.7.2). fdash checks it as New folder
does, says while the user types that a name is taken or cannot be used, and does not run your command with such a
one. Settings have no `format`. The folder can change before your plan runs, so give the plan a conflict policy
that harms nothing, such as `skip`.

### Settings

A plugin with `contributes.settings` gets a "Settings…" button on the plugins page. fdash draws
the form from the schema, checks every change against it (`PATCH /plugins/:id/settings`, with a
revision) and stores the values in `<config>/plugin-data/<id>/settings.json`. A `secret` string
(an API key) is write-only: the browser only learns whether one is stored, and the settings page
can replace or remove it. The plugin reads its settings, secrets included, with
`ctx.settings()`: a field never saved has the `default` of the manifest and is absent only without one,
and a stored value that the schema does not take any more, as after an update, counts as never saved. The user may choose other values
for the phone, except of secrets, and each call gets those of the device it comes from (a task those of the device that
started it). So read them in every call and never keep them from one call for the next.

The server code of a [described screen](#described-screens) changes them with `await s.saveSettings({ size: 5 })`,
under the same rules as `page.saveSettings` below: name only what changes, the answer is all of them, as `s.settings()` gives
them, and a field that is unknown, `secret` or does not take the value is refused, here with the code `invalidInput`. A value that
holds already is not saved. Only the fields you name are checked: a required one that has no value yet stops no save of another, while
fdash's own settings page, and `page.saveSettings` with it, asks for every required field. Every open screen and page of the plugin hears of a change, whoever made it: a screen through `onSettingsChanged`.
Commands, tasks and all other server code only read settings; an operation has none, so give it what it needs in its `input`.

A page reads its plugin's settings with `page.settings()` (capability `frame.settings` in
`capabilities.uses`): the values of the fields that are not secret, as the settings page shows them
(a field never saved has its default); secrets never reach a page. fdash reads them while the page
loads, so the first call answers at once. Read them at start, and take a change made while the page is
open from `page.onContext`. It resolves `undefined` on an fdash without the capability.

A page changes them with `page.saveSettings({ wrap: true })` (capability `frame.settings.set` in
`capabilities.uses`), for a switch in the viewer itself, say. Name only the fields to change; the answer is
all of them, as `page.settings()` gives them. A field that `contributes.settings` does not declare, a `secret` one or a
value the field does not take is refused with `VALIDATION_ERROR`, and then nothing changes. fdash tells every other open page
of the plugin, also in other windows and on other devices.

**One value for every device, and one for the phone.** The user can give any setting that is not secret another value on phones.
You declare one field and do nothing more: a page gets the values for the device it is on, what it saves on a phone holds
on phones and what it saves elsewhere holds everywhere the phone has no value of its own. Do not declare a second field
for small screens.

### Keys of commands

`contributes.commands[].keys` are the keys a command begins with, in a file list. Only keys that type nothing are given: with Ctrl, Alt or Meta, or named and
function keys (`Shift+F9`, `Shift+Delete`). `N`, `Shift+8`, `Slash` and the digits and signs of the keypad are not, as letters filter the list. The
manifest is not refused for it. fdash gives a key only when none of its own commands, the browser, a
dialog or a command of a plugin before yours (by plugin id) needs it. For each key it did not get, the keyboard settings say at your
command why. Menus show the keys and the settings let the user change them, so
never write them into a title. For keys inside your own page or screen see [Shortcuts](#shortcuts).

### When clauses

A small expression language over context keys, evaluated by fdash: `&& || !`, `== != < <= > >=`,
parentheses, strings, numbers, `true`, `false`, and `key in ['a', 'b']`. A comparison with an
unknown key is false. Keys (`WHEN_CONTEXT_KEYS`): `selectionCount`, `targetCount`, `targetKinds`,
`allFiles`, `allFolders`, `targetExtensions` (`.zip`; `""` for none), `hasListing` (the active
tab lists entries), `inFolder` (it lists a folder, not the roots), `inMount`,
`rootWritable`, `folderWritable`, `showHidden`, `sortKey`, `sortDescending`, `viewMode`,
`tabLocked`, `selectionMode`, `layout` (`dual`, `single`), `input` (`fine`, `coarse`), `host`
(`server`, `desktop`), `canOpenWithSystem`, `canRevealInOs`, `canDragOut`, `canUseSystemTrash`
(and the brief's names `selectionKinds`, `fileExtensions`, `pointer`). "Targets" are the marked
entries, else the entry under the cursor. Example: `"allFiles && targetExtensions in ['.zip']"`.

## Capabilities

Features of fdash a plugin relies on are named capabilities (ADR-0020). The manifest lists them
in `capabilities.requires` and `uses`, `definePlugin` repeats them (fdash compares the two in the
handshake), and a plugin requiring one fdash does not offer is not started; nor is one built
for a version of the plugin API that fdash does not have (see [Versioning](#versioning-and-compatibility)). The check is the
same for the plugin host, a task and an operation. New features arrive as new names; names are
never reused.

| Capability                | Needed for                                               |
| ------------------------- | -------------------------------------------------------- |
| `commands`                | command handlers                                         |
| `tasks`                   | tasks                                                    |
| `files.read`              | `t.files` in tasks and operations, `openFile` in screens |
| `job.progress`            | `t.progress`                                             |
| `job.ask`                 | `t.ask`                                                  |
| `settings.read`           | `ctx.settings()`                                         |
| `kv.global`, `kv.user`    | `ctx.kv` with the `global` or `user` scope               |
| `log`                     | `ctx.log`                                                |
| `http.fetch`              | `t.http` in tasks                                        |
| `vfs.provider`            | VFS providers                                            |
| `operation.streams`       | plugin operations                                        |
| `operation.download`      | the download role of an operation                        |
| `jobs.drafts`             | `actions.createDraft`                                    |
| `frame.v2`                | pages, frame protocol 2                                  |
| `frame.v1`                | withdrawn: frame protocol 1, use `frame.v2`              |
| `frame.viewer.showing`    | `page.showing(path)` in a viewer                         |
| `frame.viewer.neighbours` | `page.neighbours(path)` in a viewer                      |
| `frame.renditions`        | `page.rendition(path, edge)` in a viewer                 |
| `forms`                   | `actions.openForm`                                       |
| `columns`                 | column values                                            |
| `renditions`              | rendition handlers (thumbnails, previews)                |
| `frame.settings`          | `page.settings()` in a page                              |
| `frame.settings.set`      | `page.saveSettings(values)` in a page                    |
| `frame.text`              | `page.text(path)` in a viewer                            |
| `frame.state`             | `page.saveState(state)` in a page                        |
| `frame.tab`               | `contributes.pages`: pages in tabs                       |
| `screens`                 | `contributes.screens`: described screens                 |
| `frame.drop`              | `page.onFilesDropped` in a page in a tab                 |
| `frame.tasks`             | `page.startTask()`, `page.onJob()`                       |
| `frame.kv`                | `page.kv` in a page                                      |
| `plan.edit`               | the operation `editFile`                                 |

### Renditions

A rendition is a smaller image of a file: a list thumbnail or a large preview (ADR-0034). A plugin
declares `contributes.renditions` and handles them in `definePlugin({ renditions })`:

```ts
renditions: {
  image: async (source, ask, ctx) => {
    const head = await source.read(0, 65_536); // an opened file, see "Reading files"
    // ... decode, resize so the longer edge is at most ask.maxEdge, encode in ask.formats[0]
    return {
      format: "webp",
      width,
      height,
      sourceSize: { width: sourceWidth, height: sourceHeight }, // the image's own upright size
      placeholder: { format: "thumbhash", value },
      bytes,
    };
  },
},
```

`sourceSize` is optional but worth giving: viewers size and zoom the picture by it before the
original loads, and load the original only when it is larger than the rendition.

fdash picks the size (buckets of 128, 256, 512, 1024 and 2048 pixels), renders one file at a time
per plugin within `renditions.renderTimeoutSeconds`, caches the result by path, size, modification
time, plugin version and size, and remembers expected failures (`pluginError("invalidInput", ...)`,
`unsupported`, `notFound`; a file over the input limit counts too) so a file is not tried again until it changes. After a failure the
plugin's host process is started fresh. The harness tests a handler with `harness.render(id, bytes)`.

## Server code

The server module's default export is `definePlugin(...)` from `@fdash-app/plugin-sdk/server`:

```ts
import { actions, definePlugin } from "@fdash-app/plugin-sdk/server";

export default definePlugin({
  requires: ["commands", "tasks", "files.read", "job.progress"],
  uses: [],
  activate(activation) {}, // once per host process, before the first call
  deactivate() {}, // before the host stops; keep it short
  commands: { "word-count.count": (request, ctx) => actions.startTask("count", {}) },
  tasks: { count: async (input, t) => ({ report: undefined }) },
  vfsProviders: {}, // by contributes.vfsProviders[].id
  columns: {}, // by contributes.columns[].id: (entries, ctx) => one JSON value per entry
  operations: {}, // by contributes.operations[].id
});
```

Every handler gets a context: `ctx.call` (`{ id, caller: { userId, displayName } }`, the owner in
fdash 1.x), `ctx.signal` (`aborted`, `onAbort(listener)`: the call is no longer needed),
`ctx.log.write(level, message, fields?)` (a line in the log of the server, cut after 4,000 UTF-16 units, with your
`pluginId` and in a task the `jobId`; `fields` is any JSON, written below the key `fields`, or only its size as
`fieldsTooLarge` above 64 KiB; never file content or secrets),
`ctx.kv.get/set/delete/list(scope, ...)` with the scopes `global` (the whole instance) and `user`
(the caller; a key has 1 to 256 UTF-16 units, a value at most 64 KiB as JSON, all data of the plugin together at most 64 MiB, or `set` fails with
`invalidInput`), and `ctx.settings()`. Many parallel calls of the host count into the memory fdash
keeps for the plugin until they are answered (at most 256 MiB, then the plugin is ended), so work
through long lists in portions. Server code must not import Node I/O modules (`node:fs`,
`node:net`, `node:child_process`, ...), read environment variables or use native addons: they fail
under the permission model, and a later fdash may run plugins elsewhere. The SDK uses no Node or
DOM types.

### Errors

Expected failures are thrown as `pluginError(code, message)`; fdash shows the message. Any other exception counts as a
plugin failure. A call to fdash that fails throws an error with one of the same codes, also in the middle of a file
that is read. Nothing has to be caught: an error that goes on ends the command or the job and is shown.

| Code               | What happened                                                                                                                    | What to do                                                              |
| ------------------ | -------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------- |
| `notFound`         | the item, root or mount is not there (any more)                                                                                  | leave the item out and go on, or list the folder again                  |
| `alreadyExists`    | something else has this name                                                                                                     | choose another name                                                     |
| `notADirectory`    | a folder was needed, this is something else                                                                                      | treat it as a file, or leave it out                                     |
| `permissionDenied` | no right to it, outside of what the plugin may use, a read-only disk or plugin store; on Windows also a file about to be deleted | do not try again; say which item it was                                 |
| `invalidInput`     | the arguments of the call are wrong                                                                                              | a mistake in the plugin, or in what the user gave it: say what is wrong |
| `unsupported`      | this fdash, disk or file cannot do that                                                                                          | do without it                                                           |
| `cancelled`        | the user cancelled, or nobody waits any more                                                                                     | stop, and let the error go on                                           |
| `timeout`          | no answer in time                                                                                                                | try once more at most                                                   |
| `noSpace`          | the disk is full or a quota is used up                                                                                           | stop: the next write fails too; say how much is needed, if you know     |
| `busy`             | another program holds the item (Windows more often than Linux)                                                                   | go on with the others and try it again at the end, then name it         |
| `changed`          | a file got shorter while one read of it ran, or the archive or picture given to a call is not what it was                        | throw away what was read; ask for its `stat` again and begin anew, once |
| `ioError`          | any other failure of a disk, a connection or a stream                                                                            | leave the item out and name it, or let the error go on                  |
| `pluginError`      | a failure of the plugin itself, or of fdash with no better code                                                                  | let it go on                                                            |

**Treat a code you do not know as `ioError`.** `errorCodeOf(error)` of the SDK does it: it answers the code of an
error, `ioError` for a code it does not know and `undefined` for an exception that is no such error. A component meets
no unknown code, because one built with another list does not load.

- A read gives at most `length` bytes and ends with the file, without an error: nothing at all when `offset` is at or past
  the end. `changed` comes when the file got shorter than it was when the read opened it, or, for the source of a mount
  or a rendition, shorter than the size the plugin was told. A file that shrank between `stat` and the read only gives fewer
  bytes, so compare their number with the size where it matters. A read without a `length` goes to the end
  the file has then, so one that grows is read with what was added. On a file system that reports more bytes than a file
  holds (Linux sysfs) it ends with `changed`: name a `length` there.
- A full disk while the bytes of an output are written ends the job with that error; the plugin's `write` does not hear of it.

## Commands and actions

A command handler gets `{ commandId, selection, cwd?, layout, pointer, formValues?, formContext? }`
(`selection` are the targets as `VfsPath`s) and returns an action within the call budget:

| Action                                 | Effect                                                                                                  |
| -------------------------------------- | ------------------------------------------------------------------------------------------------------- |
| `actions.none()`                       | nothing                                                                                                 |
| `actions.message(level, text)`         | a notice (`info`, `warning`, `error`)                                                                   |
| `actions.startTask(id, input, label?)` | starts the task as a job; `input` is plain JSON                                                         |
| `actions.submitPlan(plan)`             | shows the plan's preview; nothing runs until the user confirms ([or not](#changes-without-the-preview)) |
| `actions.openPath(path)`               | opens the path in fdash (the caller must be able to read it)                                            |
| `actions.createDraft(template)`        | a job that waits on the jobs bar until Start; needs `jobs.drafts` (ADR-0027)                            |
| `actions.openForm(form)`               | asks the user with a form, then runs `form.submitCommand`; uses `forms`                                 |

`actions.openForm({ title, schema, initialValues?, submitCommand, context? })` shows a form drawn
from `schema` (a [form schema](#form-schemas)): a dialog with a mouse, a bottom sheet on a phone.
fdash checks the answer against the schema, then runs `submitCommand` (a command of the same
plugin, often the one that opened the form) where the form was opened, with the answer in
`request.formValues` and `context` in `request.formContext`. `context` stays in fdash and never
reaches the browser. A command that sees `formValues` undefined opens the form; with them it acts:

```ts
"zip.pack": (request) =>
  request.formValues === undefined
    ? actions.openForm({
        title: "Pack into zip",
        schema: { type: "object", properties: { name: { type: "string", title: "Archive name" } }, required: ["name"] },
        initialValues: { name: "photos.zip" },
        submitCommand: "zip.pack",
      })
    : actions.submitPlan(packPlan(request, String(request.formValues.name))),
```

A `VfsPath` is `{ rootId, mounts, segments }`; each segment is `{ tag: "text", val }` or, for a
name that is not UTF-8, `{ tag: "bytes", val: <base64> }`. Keep paths structured: never join
names into strings. The SDK's path types are interfaces, so convert a path to plain JSON for task
input (the template's `pathJson`).

## Columns

A column (`contributes.columns`, capability `columns`) adds a cell to every row of the
details list. fdash asks the handler only for the rows on screen, in batches of at most 200
entries (`{ path, kind, size?, mtimeMs? }`), within the call budget, and caches the answers by
plugin version, path, size and modification time; the listing never waits for them. Answer one
value per entry in order: a number for `number` and `date` (epoch milliseconds) columns, a string
for `text` and `badge`, `null` for none. A value of another type shows as empty.

```ts
columns: {
  "word-count.size-kb": (entries) => entries.map((e) => (e.size === undefined ? null : Math.ceil(e.size / 1024))),
},
```

## Tasks

A task is long work run as a job: progress, cancel and kill work as for every job, and the task
runs in its own process. It returns `{ plan?, report? }`.

```ts
async function count(input: JsonValue, t: TaskContext) {
  for await (const entry of t.files.list(folder)) {
    /* every entry, paged */
  }
  const file = t.files.open(path, await t.files.stat(path)); // or an entry of `list`
  for await (const chunk of file.stream()) {
    /* Uint8Array chunks */
  }
  t.progress({ phase: "working", itemsDone, itemsTotal, bytesDone, bytesTotal, current });
  const answer = await t.ask({ title, message, choices: [{ id: "yes", label: "Yes" }] });
  if (t.signal.aborted) throw pluginError("cancelled", "Cancelled");
  return { report: { title: "Word count", columns: [{ id: "name", title: "Name", kind: "text" }], rows } };
}
```

`t.files.stat` of a folder says in `writable` whether fdash may change what is in it: `false` in a
root that is read-only, where every plan would fail. Ask it before long work whose plan writes there.
It is about fdash's configuration, not about the rights of the operating system, which may still
refuse a step. Files, listings and the files of an operation do not have it. The harness option
`readOnlyRoot` makes the fake root read-only.

`t.files` (`stat`, `list`, `open`) reads only what `permissions.fs: "read"` allows, read-only.
`t.progress` moves the job's bar and numbers; its text `current` is accepted but not shown yet.
A report is a table: `columns` (`id`, `title`, `kind`: `text`, `number`, `date`, `badge`) and
`rows`, one JSON object per row keyed by column id.

## Reading files

Server code reads every file in the same way, as an opened file. fdash reads it; the plugin never
gets a path of the operating system.

| Where                    | The opened file                                           | In Rust                            |
| ------------------------ | --------------------------------------------------------- | ---------------------------------- |
| a task, an operation     | `t.files.open(path, entry)`, `op.files.open(path, entry)` | `OpenFile::at(call, path, &entry)` |
| an archive of a provider | `source` of `open`, until the mount closes                | `OpenFile::of_mount`               |
| a rendition              | `source`, while the handler runs                          | `OpenFile::of_rendition`           |
| a described screen       | `await openFile(path)`, until you or the screen close it  | `cx.open_file(&path)`              |

It has `name`, `size` and two ways to its bytes:

- `read(offset, length)`: a part that fits into memory, at any offset, such as the header of a format.
- `stream({ offset, length })`: the bytes one after another, all without a range. Use it for a whole file, however large.

Both give fewer bytes only when the file ends, never an error, so a parser may ask for more than there is and has to
look at what came. `entry` is what `stat` or `list` told; opening asks fdash nothing. An archive may not tell
the size of a file in it: `size` is absent then (`None` in Rust), and `stream` without a range gives all its bytes. So use
`stream` for the whole file, and `size` only where you need it before.

Every read sees the file as it is at that moment, not as it was when you opened it. One that got shorter gives fewer bytes, one that
was replaced gives the bytes of the new file, and one that is gone fails with `notFound`. Only within one read or
stream, and for the source of a mount or a rendition, does a file that got shorter fail with `changed`
([Errors](#errors)).

A stream that you began holds a thread of fdash and up to 2 MiB until it is read or left. Leave the loop (`break`) when you have
enough; do not keep an iterator that you do not read.

### Text

`openText(file)` takes any opened file and gives its text. fdash finds out the encoding and decodes it, as the text
viewer does, so your code never does:

```ts
const log = openText(t.files.open(path, entry));
for await (const { number, text } of log.lines()) {
  if (text.includes("ERROR")) rows.push({ line: number, text });
}
```

- `lines()` gives one line after another, for a file however large; one line has to fit into memory. `number` is the line's in the text
  viewer, the first is 1, and `text` has no line break (`\n` or `\r\n`). A line break at the end of the file begins no
  further line. Each call reads the file anew.
- `encoding` is `utf-8`, `windows-1250`, `iso-8859-2`, `windows-1252`, `utf-16le` or `utf-16be`, known from the first line on. A byte order
  mark decides and is left out. A file that is not UTF-8 is read in the likeliest of the others; a few words may be too little to tell Windows-1250 from Windows-1252. Bytes that are no text are `\ufffd`.
- `openText(file, { encoding: "windows-1250" })` reads it in that one, whatever its bytes say. Take it where your format names the
  encoding. In Rust: `open_text(&file).read_as(TextEncoding::Windows1250)`.
- `size` is that of the file in bytes.

In Rust: `open_text(&file)`, `text.lines()` and `while let Some(line) = lines.next().await?`. The test harnesses read a text in
UTF-8, or in UTF-16 with a byte order mark or when you name it, and refuse any other with `unsupported`.

## Plans and plan operations

A plan is `{ title, operations, conflictPolicy, shows? }`; `conflictPolicy` is `ask`, `overwrite`, `skip`,
`rename` or `overwriteIfNewer`. Operations:

| Operation         | `val`                                             |
| ----------------- | ------------------------------------------------- |
| `mkdir`           | `{ path }`                                        |
| `copy`, `move`    | `{ from, to }`                                    |
| `rename`          | `{ path, newName }` (a segment)                   |
| `delete`          | `{ path }`                                        |
| `writeFile`       | `{ path, content }`, `content` `{ tag: "text"     | "base64", val }` |
| `editFile`        | see [Changing a file](#changing-a-file)           |
| `pluginOperation` | `{ operationId, input, inputs, declaredOutputs }` |

A command returns a plan with `actions.submitPlan(plan)`, a task as `{ plan }`. fdash validates
every operation (roots, permissions, targets), shows the preview (each operation can be deselected) and runs it as a job.

`shows` is the path of the entry the user wants to see, such as the file you make: when the job is done, the cursor
of the panel that asked goes there (since plugin API 0.7.2). It goes there too when the step was skipped because the
entry was there already. Under `rename` it is the path you named, not the new name.

```ts
actions
  .submitPlan({
    title: `Create file "${name}"`,
    operations: [{ tag: "writeFile", val: { path, content: { tag: "text", val: "" } } }],
    conflictPolicy: "skip",
    shows: path,
  })
  .directly();
```

### Changes without the preview

Some changes need no question: the user asked for exactly this one, such as saving what they wrote. Two things together leave the preview out:

1. The manifest asks for it, so the owner sees it before installing: `"permissions": { "changes": "direct" }` and `"api": "^0.7.2"`.
2. The plan says so, each time: `actions.submitPlan(plan).directly()`. The answer of a task says it in the same way.

```ts
handler: (request) => actions.submitPlan(notePlan(request)).directly(),
// The answer of a task, alone or with a report.
run: (input) => actions.submitPlan(savePlan(input)).directly(),
run: (input) => ({ report, plan: actions.submitPlan(savePlan(input)).directly().val }),
```

In Rust it is `submit_plan(plan).directly()`, with `.into()` where a command or a task answers it.

- **Only the question is left out.** Rights, checks, conflicts and their questions, limits, recovery and undo are the same, and the job is in the list as any other.
- **The plan may be previewed all the same, and that is no error:** the owner can take the permission back at any time. Your plugin is not told, so never
  say that something was changed before its job ended.
- A plan is always previewed when it has a `delete`, when it replaces files unasked (`overwrite` or `overwriteIfNewer` with anything but `mkdir` and
  `editFile`), and when it changes a file that has several names (hard links). Use `ask`, `skip` or `rename`.
- Keep the preview for a change that is large or that your plugin guessed.

### Changing a file

`editFile` (capability `plan.edit`) changes a part of an existing file, such as the tags
of a song. Your plugin still writes nothing: it says what the whole new file is, as pieces, and fdash makes it, compares it and puts it in
the place of the old one.

| Field      | Content                                                                                                                                                                                                          |
| ---------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `path`     | the file; no link, and no file in an archive                                                                                                                                                                     |
| `expected` | `size`, `mtimeMs`, and `parts` (`offset`, `length`, `sha256`) of what you read                                                                                                                                   |
| `pieces`   | the new file in order: `old` (a range that stays), `new` (bytes), `zeros`, `file` (a range of another file)                                                                                                      |
| `changes`  | `{ label, before?, after? }` for the preview, in words for the user; give the same thing the same `label` in every file: what most files of a folder share is said once, and a file with another value is marked |
| `keepTime` | keep the modification time; a backup that compares size and time then misses the change, so say `false`                                                                                                          |

- `old` pieces go forward and never overlap. **Every byte that you drop must lie in one of `parts`**, so nothing goes that you did not read.
- A plan carries at most 1 MiB of new bytes per file and 32 MiB in all. A larger picture comes as a `file` piece.
- When the file is not the expected one at the moment of writing, it stays and the job warns. Never repeat the plan by yourself then: read the file again.
- **Read the result before you return it.** `editedFile` gives your own parser the new file before it exists. Compare the
  tags, and that the sound begins with the same bytes.
- **Leave padding.** This version of fdash copies the whole file for each edit. A later one is to change a file of unchanged layout in place,
  without a copy. Use the padding of the format first, and grow by several KiB at once, in multiples of 4 KiB.

```ts
import { editedFile, expectedFile, newPiece, pluginError } from "@fdash-app/plugin-sdk/server";

// `readTag` and `makeTag` are yours: they know the format. The tag stands at the start and is `tag.length` long.
const entry = await t.files.stat(path);
const file = t.files.open(path, entry);
const { size = 0 } = entry;
const tag = await readTag(file);
const pieces = [
  newPiece(makeTag({ ...tag.fields, title: "New" }, tag.length)),
  { tag: "old", val: { offset: tag.length, length: size - tag.length } },
] as const;
if ((await readTag(editedFile(file, pieces))).fields.title !== "New")
  throw pluginError("invalidInput", "The new tag does not read back");
const expected = await expectedFile(file, entry.mtimeMs ?? 0, [{ offset: 0, length: tag.length }]);
const changes = [{ label: "Title", before: tag.fields.title, after: "New" }];
operations.push({ tag: "editFile", val: { path, expected, pieces, changes, keepTime: false } });
```

In Rust the module `edits` of the SDK has the same: `EditedFile`, `new_piece`, `file_part`, `expected_file`.

## Plugin operations and the download role

An operation (`contributes.operations`) is plugin code inside a plan job: it reads its `inputs`
and writes only its declared outputs, through streams fdash opens into partial files and renames
when they end. It needs `operation.streams`.

```ts
operations: {
  async pack(input, op) {
    // op.request: { operationId, input, inputs, outputs, outputKind }
    const [path] = op.request.inputs;
    const file = op.files.open(path, await op.files.stat(path));
    for await (const chunk of file.stream()) { /* ... */ }
    await op.outputs.mkdir(path);                          // directory outputs only
    const written = await op.outputs.write(path, chunks);  // "written" or "skipped" (conflict policy)
    op.progress({ bytesDone });
  },
},
```

When fdash skips anything the operation writes (a name that is taken or cannot be stored), a later
`delete` of its inputs in the same plan is skipped too, with a warning.

A `pluginOperation` step names the operation without the plugin id. With the **download role**
(`"download": { "label": "Zip", "extension": ".zip", "mime": "application/zip" }`, capability
`operation.download`) fdash offers the operation for downloading folders and selections: it runs
it with the selection as `inputs`, `outputKind: "download"` and one output whose path is the
file name, and streams the file to the browser (ADR-0033). An operation that writes one file
needs no change for it.

## VFS providers

A provider opens a file as a read-only folder (Enter on a matching file, or "Open as"). It reads
the file only through fdash, at any offset, also inside other archives:

```ts
vfsProviders: {
  zip: {
    async open(source, ctx) {          // source: an opened file, see "Reading files"
      return {
        stat(path) { /* Entry */ },    // path: segments below the archive's root
        list(path) { /* Entry[] */ },
        async *read(path, range) { /* Uint8Array chunks */ },
        close() {},
      };
    },
  },
},
```

Browsing runs in the plugin host; copying out of an archive runs the same code in a job's
sandbox. A provider keeps nothing between mounts.

**Give exactly the bytes you tell.** The `size` in an entry is a promise: a read that gives fewer or more bytes, of the
whole file or of the range asked for, fails, so that a damaged archive never becomes a short copy. Leave `size` out when
you do not know it; nothing is checked then, and the file can be copied but not opened in a viewer. When the source ends
early, throw: a read answers fewer bytes at the end of the archive, not an error.

## HTTP and the network allowlist

Tasks reach the network only through `t.http.fetch({ method?, url, headers?, body?, timeoutMs? })`
(capability `http.fetch`); fdash makes the request, the plugin process has no network. The
response has `status`, `headers`, `header(name)` and the body once as `body()` (chunks),
`bytes()`, `text()` or `json()`. Only `http` and `https` URLs to hosts in `permissions.network`
are allowed: an entry is a host (`api.example.org`), a host with a port (`api.example.org:8443`)
or `*.example.org` (subdomains, not `example.org` itself); without a port only the scheme's
default port. Redirects are not followed, the timeout defaults to 30 s (at most 120 s), and
request bodies are text. Other hosts fail with `permissionDenied`. Command handlers and pages get
no HTTP from fdash; a page could navigate its own frame, which fdash cannot prevent, and the
install dialog says so.

## Viewers and frame pages

A viewer that lists, reads or edits needs no page: take the [screen of a viewer](#the-screen-of-a-viewer), which fdash draws.
The other kind is a plain HTML page (`ui/index.html` with its script) that fdash shows in an
`<iframe sandbox="allow-scripts">` with a strict Content-Security-Policy: scripts only from the
plugin's own files, no cookies, no access to fdash's page. The policy has no `'unsafe-eval'` either; the
SDK's message schemas validate without generating code in a browser, so a page needs nothing for
that, but a library that uses `eval` or `new Function` fails there. It needs `frame.v2`, and
`permissions.fs: "read"` to read files. The page talks to fdash only through
`@fdash-app/plugin-sdk/web`, bundled into the page:

```ts
import { connect } from "@fdash-app/plugin-sdk/web";

const page = await connect(window); // theme applied, fdash's keys forwarded
const file = page.file; // { path, displayName, size?, mimeType? }
const { url } = await page.fileUrl(file.path); // short-lived capability URL, supports Range (the first call answers at once)
const response = await fetch(url);
page.onContext(({ locale, settings, shown }) => apply(locale, settings, shown)); // all of it, when a part changed
const isPhone = page.device === "phone"; // anything else: treat it as a computer
page.onShortcut("find", () => openFind()); // a shortcut that the manifest names for this viewer or page
page.onFocus(() => element.focus());
page.giveBackFocus();
await page.showing(otherPath); // viewer moved to another file of its folder
const around = await page.neighbours(file.path); // { index, count, first, previous?, next?, last }, or undefined
const shown = await page.rendition(file.path, 1920); // a smaller image of the file, or undefined
await page.call("listDirectory", { path }); // also: stat, invokeCommand, openPath, showMessage
```

Give an `<img>` that draws `url` itself the attribute `crossorigin="anonymous"`. fdash names the type of a file by the
ending of its name, with `nosniff`, and without the attribute the browser refuses a picture named `photo.txt`
(`ERR_BLOCKED_BY_ORB`), which fdash opens in your viewer because of its content.

`invokeCommand { commandId }` runs one of the plugin's own commands on the file the page shows,
as a menu would, and answers `null` as soon as fdash took it: the command's outcome (a message, a
plan to confirm, a job) shows in fdash, not in the page. Call it when the user presses something in the page: while
they are elsewhere it rejects with the code `CONFLICT`, and a form or a plan that comes after they left is discarded. The SDK checks every call's params before
sending (a `FrameCallError` with `VALIDATION_ERROR` otherwise), and fdash checks them again.

A viewer that goes from file to file asks `page.neighbours(path)` which one comes next (list
`frame.viewer.neighbours` in `capabilities.uses`; needs `permissions.fs`). It answers with the files this viewer opens, by the
rules in its manifest, in the order the user sees: that of the list the viewer was opened from, with its hidden files and its filter. Without that
list the user's settings for new tabs count. `path` always has a place, even when the list hides it. Ask again after each step
and in `page.onNeighboursChanged(listener)`, which is called when the user sorts or filters the list or its files change.
Do not list and sort the folder yourself, except where `page.neighbours` gives `undefined`: that fdash does not offer it.

The user may move a viewer, or a [page in a tab](#pages-in-tabs), to a window of its own. Forms, previews of plans, questions of jobs and messages
show there. The panels do not, so `openPath`, and `invokeCommand` with a command that opens a page or a screen, reject with a
`FrameCallError` with the code `UNSUPPORTED`; fdash tells the user to attach the tab back. `page.detached` is
`true` in such a window: a page can hide the buttons that need these calls. The page is loaded again when it moves, and gets
what it saved with `page.saveState`.

The channel belongs to the document that connected (frame protocol 2): fdash sends a random token
in its first message and answers only messages that carry it, which the SDK does for you. If the
page navigates its frame (a link the user follows, a reload), the new document has no token and
fdash stops answering, so a page reached from a plugin page never gets the plugin's file access.

Start the page's head with the SDK's theme script, before anything else that draws, and link the
SDK's base styles after it:

```html
<head>
  <meta charset="utf-8" />
  <script vite-ignore src="fdash-theme.js"></script>
  <link rel="stylesheet" vite-ignore href="fdash-page.css" />
  ...
</head>
```

`fdash-page.css` (`@fdash-app/plugin-sdk/page/fdash-page.css`) is the look fdash's own viewers
share, in fdash's theme with fallbacks: the page as a column, a `header` (status, note, buttons;
`.group` keeps controls together, `#notice` is the note) above a `main` that fills the rest,
scrolls and takes the focus without an outline. Add your own rules in the page; fdash's built-in
pages never restyle its selectors (`plugin-pages.test.ts`).

fdash puts its theme tokens in the fragment of the page's URL (`#--fd-fg=...`, never sent to a
server) and this script applies them before the first paint, so the page is styled from its
first frame; without it the page shows its own fallbacks until `connect` gets the theme. Ship the
file with the page: it is `@fdash-app/plugin-sdk/page/fdash-theme.js`, a classic script (not
`type="module"`, `defer` or `async`, which run too late), and the page's CSP runs scripts only
from the plugin's own files, never inline ones. With Vite, build the page with the SDK's
configuration, which copies both files next to it, and mark the tags `vite-ignore` so Vite leaves
them as they are (the template does both):

```ts
// vite.ui.config.ts
import { pageViteConfig } from "@fdash-app/plugin-sdk/vite";
import { defineConfig } from "vite";

export default defineConfig(pageViteConfig()); // pageViteConfig({ ...your options }) merges them in
```

`@fdash-app/plugin-sdk/vite` is build-time code for Node, apart from the SDK's runtime entries;
`vite` is its optional peer dependency.

A viewer opens fast because fdash asks for the opened file's content URL while the page loads and
hands it over with `init`: `page.fileUrl(page.file.path)` answers the first time without a round
trip. Later calls (the URL expired, a read failed) ask fdash for a new one.

A URL lives at most an hour and ends when the server restarts. Read through `fileAccess`, which
applies one rule on every page:

```ts
import { fileAccess } from "@fdash-app/plugin-sdk/web";

const access = fileAccess(page, file.path);
const response = await access.fetch((url) => fetch(url, { headers: { Range: "bytes=0-65535" } }));
await access.load((url) => {
  image.src = url;
  return image.decode();
}); // an element
access.forget(); // Retry: the next read asks fdash for a new URL
```

The rule: the URL held is used until 30 s before it ends (`FILE_URL_MARGIN_MS`), then fdash is
asked again. An answer of 403 or 410, or a network error once the URL has expired, asks fdash for
a new URL and reads once more, whatever that answers. Any other network error forgets the URL and
rejects, so the next read (Retry) asks fdash again. An element (`<img>`, `<video>`) cannot see the
status: any failure of `load` asks for a new URL and loads once more. `contentRangeTotal` reads
the file size from a `Content-Range` header.

The page shell of fdash's viewers is in the SDK too: `viewerChrome({ status, notice, retry })`
drives the header (`status`, `note`, `fail(text, { retry, status })`, `clear`, `onRetry`), and
`openViewer(window, { region, chrome, noFile })` connects, takes the locale, names the reading
region after the file and gives it the focus now and whenever fdash hands it over.

An image viewer shows a large picture faster from a rendition (ADR-0034): list
`frame.renditions` in `capabilities.uses` and call `page.rendition(path, edge)` with the longest
edge the picture is drawn at in device pixels (CSS pixels times `devicePixelRatio`). The answer
has, each when fdash has it, `url` (a capability URL of the rendition: immutable bytes, readable
with `fetch` or `<img>`, the file's newest content), `edge` (the size fdash chose: its nearest
size at least as large, at most 2048), `pixelSize` (the source image's own size) and
`placeholder` (`{ format: "thumbhash", value }`, a ThumbHash in base64 to draw blurred at once).
No `url` means fdash has no rendition of the file: show the original. fdash asks for the opened
file's rendition at the frame's size while the page loads and hands it over with `init`, so the
first call for it answers without a round trip when that size covers the ask. `page.rendition`
resolves `undefined` on an fdash without the capability. Load the original (`fileUrl`) only when
zoom draws more pixels than the rendition has, as the built-in image viewer does.

fdash asks the opened file's rendition with `fittedEdge(stage, devicePixelRatio, pixelSize)`: the picture
fitted to the frame, at a pixel ratio of at most 2 (`MAX_RENDITION_PIXEL_RATIO`). On a phone it asks with
`defaultFittedEdge`, which is the same but at most 1024 (`SMALL_STAGE_EDGE`) on a stage whose longer edge is at most 1000 CSS
pixels (`SMALL_STAGE_CSS_EDGE`). The SDK exports both, with `fitScale` and `isSmallStage`. When it knows the source's pixel size, the rendition in `init` is sized
by it, and it answers the page's first `rendition` call for the file whatever size that asks.

A viewer that shows only a part of a large text file asks fdash for what needs all of it (capability
`frame.text`, needs `permissions.fs`; ADR-0051). `page.text(path).lines(at, { encoding })` finds the line that holds
a byte (`{ byte }`) or where a line starts (`{ line }`, the first is 1; past the end the last one):

```ts
const text = page.text(file.path);
const stop = new AbortController();
const { line, byte, lines, size } = await text.lines(
  { line: 120_000 },
  {
    encoding: "utf-8", // or another one of `TextEncodingDto`: here fdash does not find it out
    signal: stop.signal, // ends the scan in fdash too
    onProgress: (progress) => show(progress), // "waiting" or { read, of } in bytes
  },
);
```

`matches` finds a plain text of one line, at most 1,000 characters, ignoring case unless `matchCase` is set (letter for letter as Unicode folds them, in every
language alike: `ß` finds `ẞ` but not `ss`, and the Turkish `İ` and `ı` are no `i`); `countMatches` says how often it is there, in
all and in each part of the file (1 MiB, larger in a file over 8 GiB):

```ts
const options = { encoding: "utf-8", signal: stop.signal } as const;
const next = await text.matches({ query: "error", from: 5_000, limit: 1 }, options);
const before = await text.matches({ query: "error", to: 5_000, limit: 1, back: true }, options);
next.matches[0]; // { byte, bytes }: where it begins and how many bytes of the file it has
const { matches, parts } = await text.countMatches({ query: "error" }, options);
```

Places are bytes of the file: read what stands there with a range of `fileUrl`. Matches do not overlap, and one answer has at most 10,000. A line ends with a line feed. `lines`, the number of all of them, is there once fdash has counted the whole file. The first question reads the file up
to that place, later ones take some milliseconds. fdash runs four such scans at a time, so give up what the user no longer waits for. A failure is a
`FrameCallError`; with `details.reason` `sourceChanged` the file was changed meanwhile: ask again.

A viewer that is loaded again can be where it was: list `frame.state` in `capabilities.uses`
and call `page.saveState(state)` at every change of the user's place (its page, its zoom), with any JSON
of at most 16 KiB (`VIEW_STATE_MAX_BYTES`), nested at most 32 levels deep. Any other value throws a
`FrameCallError` (`VALIDATION_ERROR`). The SDK sends at most one state every 300 ms, the last one always,
and what waits at once when the page is hidden or goes; `null` forgets the state. For a state that takes
time to work out pass a function: it is called only for a state that is sent. `page.state` is what was
saved last, `undefined` when there is nothing. fdash loads a viewer again after a reload of the app, and
when more viewers are open than it keeps loaded in the background. The state belongs to the viewer and to
the file it shows: after `page.showing` of another file fdash has none, so save the new file's place
then. fdash keeps it on the device with the tab, does not look into it, and hands it to a later version of
your plugin as well, so check its shape. Do not save file content or secrets in it. On an fdash without
the capability `saveState` does nothing. Save a place that holds in a window of another size: fdash's PDF
viewer saves the number of the page, not pixels.

A page never waits forever: a call fdash has not answered within 20 s
(`FRAME_CALL_TIMEOUT_MS`) rejects with a `FrameCallError` (`IO_ERROR`), and fdash shows the
viewer with Retry when the page has not connected within 15 s (its files did not load). The page's frame is named after the file and the viewer's `title`. When a
content read fails (`fetch` rejects or answers an error; the server restarted, the connection
dropped), show the error with a Retry that asks `fileUrl` again and reads again, as the built-in
viewers do, rather than leaving "Loading…" on screen. Give your own reads a time limit
(`AbortSignal.timeout`).

The calls (`FRAME_RPC`): `listDirectory`, `stat` and `file.url` (need `permissions.fs`; in viewers only),
`invokeCommand` (the plugin's own commands), `openPath`, `showMessage`, `viewer.showing`
(capability `frame.viewer.showing`; `page.showing` resolves `false` when fdash does not offer
it), `viewer.neighbours` (capability `frame.viewer.neighbours`, needs `permissions.fs`), `rendition.url` (capability `frame.renditions`, needs `permissions.fs`), `text.url` (capability `frame.text`, needs `permissions.fs`; behind `page.text`) and `state.save` (capability
`frame.state`). File content never travels in messages: read it from `fileUrl`, which stays valid for
`expiresInSeconds` (at most an hour). fdash passes its theme as `--fd-*` CSS custom properties
(`--fd-fg`, `--fd-list-bg`, `--fd-font-sans`, ...) at start and on every change; give each a
fallback so the page also works alone. While the page loads fdash shows `--fd-list-bg` in its place: with
that background, which `fdash-page.css` gives it, the page does not flash as it opens. The keys fdash owns (Escape closes a viewer, F3
goes back to the list, tab switching) are forwarded by the SDK, which also follows when the user
changes them. In a viewer beside another panel they include Tab and Shift+Tab, which switch panels: give every
button and text field of a viewer a shortcut with a name in the manifest, and show its keys with `showShortcut`. With one panel, in a window
of its own and in pages in tabs, Tab moves through the page as usual. A viewer is a tab and may stay open for hours, so listen to `page.onContext` if
the page depends on the language or on the plugin's settings. The listener gets the whole context as it
is now, whichever part changed, so it may repeat what the page knows; `settings` is absent for a plugin
without `frame.settings` in `capabilities.uses`, and when fdash could not read them. It also has
`device` (`phone` or `computer`) and `shown`, whether the page is on the screen and not behind another tab: a page that
asks for something again and again stops while it is not (`document.visibilityState` does not tell). `page.device` and
`page.shown` are what they were at the start. Settings saved in another window or on another device are announced too. The SDK also refuses files dropped on the page, which the browser would open in place of
fdash; a page that takes them calls `preventDefault()` on `dragover` and `drop` itself. The SDK then
leaves the event alone, so the page also sets `dataTransfer.dropEffect` in `dragover`. Mark the viewer `"mobile": true` only when it works with
touch. Several viewers can open one file: the user chooses the default per type, and "Open
with…" lists the others.

## Pages in tabs

A plugin can open a page of its own in a tab: a tool with a list, a preview, a board. Declare the
page and a command that names it, and list `frame.v2` and `frame.tab` in `capabilities.requires`:

```json
"commands": [
  { "id": "sorter.open", "title": "Sort files…", "placements": ["contextMenu"], "page": "sorter.board" }
],
"pages": [{ "id": "sorter.board", "title": "Sorter", "page": "ui/index.html", "mobile": true }]
```

fdash opens the page itself and does not ask the server code, also when a page runs the command with
`invokeCommand`. The page opens in the panel that is not active, so the list stays in view, and on a phone
as the next tab. Every run of the command opens another tab. It is built, connected and themed like a viewer's, with these differences:

```ts
const page = await connect(window);
page.slot; // "tab" ("viewer" in a viewer); page.file is undefined
page.files; // [{ path, displayName, kind }]: what the page was opened with, or undefined
page.state; // what the page saved last, or undefined
page.saveState({ session: id }); // for the tab, not for a file
```

`page.files` holds the marked files and folders, or the one under the cursor when none is marked; `kind` is the one of
listings (`file`, `directory`, `symlink` or `other`) when the command ran. fdash keeps them in memory only and never stores them, so tell these cases apart:

| `page.files`  | `page.state` | What it means                                                                     |
| ------------- | ------------ | --------------------------------------------------------------------------------- |
| a list        | `undefined`  | The page was opened with these files, or was loaded again before it saved a state |
| an empty list | `undefined`  | The page was opened and there was nothing to hand over                            |
| `undefined`   | a value      | The page saved a state. It stands for the files from then on                      |
| `undefined`   | `undefined`  | fdash was started again before the page saved a state: the files are gone         |
| `undefined`   | `undefined`  | Or the page saved a state and later took it back with `saveState(null)`           |

So save a state as soon as the page has taken its files over, with what it needs to find its work again (an
id, not a list of thousands of files: the limits of `saveState` are those of a viewer). In the last two cases say
that the files have to be chosen again. A copy of the tab gets the files the original still has but never its state,
because two pages would write to the same work; so a copy made after a state was saved has neither.

Files can be added while the page is open: list `frame.drop` in `capabilities.uses` and listen. The user drags
files or folders from a list onto the page, which gets a dashed outline, and the page is told which ones:

```ts
page.onFilesDropped((files) => add(files)); // [{ path, displayName, kind }]
```

Nothing is copied or moved. fdash adds them to `page.files` for a page that is loaded again before it saved a state;
after that the page saves them itself. The same file may be dropped twice. Files dragged in from the computer are
refused: they have no place in fdash yet, so upload them first. On a phone a page hides the list, so give it its
files with the command.

What a page in a tab cannot do:

- **Read files.** `listDirectory`, `stat`, `fileUrl` and `rendition` reject with a `FrameCallError` with the
  code `UNSUPPORTED`, whatever `permissions.fs` says. Reading belongs to a [task](#tasks) of the plugin, where it can
  be watched and cancelled: the page [starts one](#tasks-of-a-page) with the paths of its files.

Escape is the page's own: use it for the page's details and dialogs. fdash's other keys (tabs, the other panel, the
jobs) are forwarded as in a viewer. `openPath` shows the folder and leaves the page open. `invokeCommand` runs a
command of the plugin without files (an empty `selection`). Both reject with the code `CONFLICT` when they need a new
tab and the panel has as many as it may; fdash has told the user then. A page that is in the background for long may be loaded
again, as a viewer is, so nothing that matters may live only in its memory.

### Tasks of a page

A page starts the plugin's [tasks](#tasks) itself and hears how they go. List `frame.tasks` in
`capabilities.uses`, or in `requires` when the page is of no use without them:

```ts
page.onJob((job) => show(job)); // { jobId, kind, taskId, planId, status, progress, error }
const jobId = await page.startTask(
  "sorter.scan",
  { folder: taskPath(page.files[0].path) },
  "Looking through Films",
);
await page.cancelTask(jobId);
```

- The input is any JSON of at most 4 MiB (`TASK_INPUT_MAX_BYTES`), nested at most 32 levels deep. The task gets it
  as it is, so check it there: it comes from a page. The title (at most 200 characters) names the job; without one
  it has the plugin's name.
- The paths of a page have another form than those of your server code. `taskPath(path)` of `@fdash-app/plugin-sdk/web`
  turns one into the form that `t.files` and the operations of a plan take.
- The listener hears of all jobs of your plugin, also those another page or a command started, first as they are
  when the page connects and then at every change. Compare `jobId`. `kind` is `"task"`, or `"plan"` for the job that
  carries a plan of your plugin out; both have the same `planId`. Progress comes as often as the task reports it.
- A job that ended while fdash had no connection (the computer slept) may be forgotten before the page could hear
  of it. Then it comes as `failed` with the error code `NOT_FOUND`: it may have done its work, so look at what it
  stored before you start it again.
- When the task answers a plan that is previewed, its preview opens at once if the user is still in the page (its tab is active and
  nothing else in fdash has the focus) and no other preview is open; else the plan waits on the job's card. Run takes
  nothing in the first second. Closing the preview sends the page nothing, so do not wait for a job of kind `"plan"`.
- Such a job shows on the jobs bar while it runs. It leaves the list when it ended well and has no plan or report
  left to look at, and stays when it failed (ADR-0045). fdash forgets it some minutes later, so keep results in
  `ctx.kv`, not in the job.
- `startTask` rejects with a `FrameCallError`: `PERMISSION_DENIED` when the manifest does not list `frame.tasks`,
  `UNSUPPORTED` on an fdash that does not offer it, `VALIDATION_ERROR` for an input over the limits.

### Data of a page

`page.kv` (capability `frame.kv`) is the scope `user` of `t.kv`: how a page gets what a task found, and keeps
what is too large for its state. It works in viewers as well.

```ts
await page.kv.set(`choices/${id}`, { keep: true });
const found = await page.kv.get(`found/${id}`); // undefined when there is nothing
const keys = await page.kv.list("found/"); // sorted
await page.kv.delete(`found/${id}`);
```

- Keys have at most 256 characters and values 64 KiB as JSON (`PAGE_DATA_MAX_BYTES`), nested at most 32 levels deep in a
  value from a page. All data of a plugin together have at most 64 MiB, whoever wrote them; `set` rejects with
  `VALIDATION_ERROR` beyond that, so delete what you no longer need.
- fdash does not tell the page of a change. Let a task write, and read when `onJob` says that it ended. When a page and a
  task write the same key the last one wins, so give each its own keys.
- A page never reaches the scope `global` nor secret settings. It does reach everything in the scope `user`, so do not
  keep a token there: declare a secret setting.

## Described screens

A plugin can show a screen without a web page (ADR-0050; like the whole plugin API it may still change before 1.0): the server code
says what is on it, fdash draws it. So it needs no HTML, CSS or page build, looks like fdash in every theme, works on a phone, and will
work in a fdash that is no web app. Take a [page](#pages-in-tabs) for what the elements below cannot say.

The components make the recommended look the easy way and lead to it, but they do not restrict you without a reason. You say what something means, such as a main button, a warning or a title, never a concrete size, colour or style;
fdash draws it, in every theme and with a mouse or a finger.

```ts
import { definePlugin } from "@fdash-app/plugin-sdk/server";
import { screen, state, ui } from "@fdash-app/plugin-sdk/screen";

const greeting = screen(async ({ kv }) => {
  const name = state(await kv.get("name", ""));
  return () => [
    ui.header([ui.title("Greeting")]),
    ui.textField("Your name").bind(name),
    ui.button("Save", () => kv.set("name", name.get()), { style: "primary" }),
  ];
});

export default definePlugin({
  requires: ["screens"],
  uses: ["kv.user"],
  screens: { "hello.greeting": greeting },
});
```

```json
"capabilities": { "requires": ["commands", "screens"], "uses": ["kv.user"] },
"contributes": {
  "commands": [{ "id": "hello.open", "title": "Greeting…", "placements": ["contextMenu"], "page": "hello.greeting" }],
  "screens": [{ "id": "hello.greeting", "title": "Greeting" }]
}
```

**What a plugin does not write is not there**, the header with the name too: a screen without `ui.header` has none, and its room goes to the
screen. So write the title ([The header](#the-header)).

### The state and the view

The function given to `screen` runs once when a screen opens. **Its variables are how the screen is.** It answers the view, a function that
says what the screen shows now, and which runs again after everything that happened. A handler stands at its element and just
changes the variables. There is nothing to subscribe to and nothing to update.

**What the user changes at an element is a `state`**, and the element is bound to it:

```ts
const wrap = state(true);
const order = state<"name" | "date">("name");

ui.checkbox("Wrap").bind(wrap);
ui.select("Order", { name: "By name", date: "By date" })
  .bind(order)
  .onChange(() => reload());

if (wrap.get()) {
  /* ... */
}
wrap.set(false); // in a handler, as any other change
```

- `bind` fits `textField`, `numberField`, `checkbox`, `select`, `filter` and `splitter`. A filter may offer only some of what the state can be: leave a choice out, or give it as `undefined`. One without any choice is left out. `onChange` after it is for what happens besides, and
  runs once the state has the new value.
- **`value` with `onChange`** is for a value that you decide about: one that is computed, asked about first, put right before it counts, or
  belongs to a record. Your handler gets what the user made of it, and what it does not take over does not count:

  ```ts
  ui.checkbox("Select all").value(selected.size === all.length).onChange((is) => selectAll(is));
  ui.textField("Title").value(song.title).onChange((typed) => { song.title = typed; });
  ```

  An element has the one or the other, and none of them does not compile.

  Set the value first, then save it: fdash counts the message as answered as soon as the handler has started. In
  `async (typed) => { await save(typed); song.title = typed; }` the field goes back to the old text until `save` ends.
- An emptied `numberField` is `undefined`, so its state is a `state<number | undefined>(...)`; with `required: true` it is a number.
- What no element changes by itself stays a plain variable.
- The order is always label, content or choices, handler, options.
- A handler may be `async`. Its button is busy until it ends. What it throws stands at the button or the field, so throw an
  `Error` with a sentence for the user.
- When the page is closed or loaded again, a handler that still runs is cut after 10 to 15 seconds. Long work belongs into a job.
- `false` and `undefined` in a list are nothing: `isWrong && ui.banner("...")`.
- The view only reads. What is expensive belongs into a variable that a handler sets.
- An element is known by its type, its label and its place. Give a `key` to what comes from a list, and to a button whose label
  changes ("Move 3 files"). Give each step of a flow its own `ui.step(name, parts)`.
- fdash hears of the answers of its own functions. After a `setTimeout` or a promise of your own call `redraw()`, or use `after(ms, run)`.

### Elements

| Element                                            | For                                                                                                                                                                               |
| -------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `text`, `banner`, `facts`, `image`, `link`         | Something to read, with a [tone](#what-things-mean) where it means something. A banner may have buttons; facts are names with values                                              |
| `button`                                           | `style: "primary"` for the main one, `"danger"`, `confirm` for a question first, `icon`, `open` and `show` in a [menu](#menus), `shortcut` for its keys ([Shortcuts](#shortcuts)) |
| `textField`, `numberField`, `checkbox`, `select`   | Fields. `multiline`, `suggestions`, `mixed` for several values, `onSubmit` for [Enter](#shortcuts)                                                                                |
| `snippets`                                         | Texts that go into a field at its cursor, such as `{artist}` of a template                                                                                                        |
| `textView`                                         | A text of any size to scroll, search and follow ([Texts in a screen](#texts-in-a-screen))                                                                                         |
| `textEdit`                                         | The text of a file to edit ([Texts to edit](#texts-to-edit))                                                                                                                      |
| `textPlace`                                        | Where the user is in a `textView` or a `textEdit`, in a line, a bar or anywhere else                                                                                              |
| `filter`                                           | A few choices that all show, each with a count; above seven a `select` is easier to read. Without any choice it is left out                                                       |
| `table`                                            | Rows and columns; measured with 100,000 rows, more may be slow                                                                                                                    |
| `cards`                                            | Things to choose from with a picture and more to say; the keys 1 to 9 choose                                                                                                      |
| `progress`                                         | A task, with Cancel                                                                                                                                                               |
| `row`, `column`, `bar`, `line`, `panel`, `details` | Where parts stand ([Arranging a screen](#arranging-a-screen)); `spacer` and `splitter` between them, `byRoom` for another arrangement                                             |
| `header`, `title`                                  | The [header](#the-header) of the tab, and the name in it                                                                                                                          |
| `menu`, `separator`                                | [Actions that hide behind "…"](#menus) where they lack room, and a line between two groups of them                                                                                |
| `section`, `step`, `dialog`                        | How parts belong together                                                                                                                                                         |

Write into `confirm` what the button is about (`Delete ${name}?`). The question closes when the label or the question of its button changes, or the button is
off or gone, and then nothing is pressed. So count nothing in them that changes by itself (`Delete (${left} left)`), or the question closes each time it
does. fdash cannot see that the same question is about something else by now: the key of a row names the thing in it, never its position.

Loose parts need no arrangement: fdash makes a bar of buttons and links that follow each other, and a grid of fields that do. When that is not enough,
[arrange the screen yourself](#arranging-a-screen).

**One main button.** Give `style: "primary"` to the one thing the user came for. When there are several, only that of the open dialog, else of the details,
else of the bars at the end of the screen is drawn as the main one. One that is not drawn now, as in a folded section or in details that are left out, does not count. The others are there and work: two highlighted buttons would tell the user
nothing.

### What things mean

You say what something means, and fdash decides how it looks: in both themes, with a mouse and a finger, on every device. Three words, which go together freely:

| Word       | Says                                                                                                                      | At                                                                                                    |
| ---------- | ------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------- |
| `tone`     | `info`, `success`, `warning`, `error`, or `quiet` for what needs nobody                                                   | `text`, `title`, `banner`, `bar`, `header`, `line`, `section`, a fact, a cell, a choice of a `filter` |
| `strong`   | It counts more than what is around it                                                                                     | `text`, a cell                                                                                        |
| `announce` | A screen reader says it when it changes, such as "2 of 7 found". Not for what changes many times in a second or by typing | `text`                                                                                                |

```ts
ui.text("Saved", { tone: "success", strong: true, announce: true });
ui.title("3 files are missing", { tone: "warning" });
ui.bar([ui.text("Read only"), ui.spacer(), ui.button("Unlock", unlock)], { tone: "warning" });
ui.facts([{ name: "Checksum", value: "differs", tone: "error" }]);
```

- Each tone but `quiet` has a sign beside its colour, which a screen reader says as "Warning". So write no sign and no "Warning:" of your own into the text.
- The tone of a bar or a line is one sign at its beginning, and its texts take the colour unless they have a tone of their own.
- The badge of a card has its own word, `badgeTone`; the tone of a section is that of its title.
- A button and a field have no tone. A button says what it does (`style: "primary"` or `"danger"`), a field what is wrong with it (what its handler throws).
- `style: "quiet"`, `"strong"` and `"status"` of a text are the words of SDK 0.7.0 for `tone: "quiet"`, `strong` and `announce`. They still work and are deprecated.

### Shortcuts

A plugin names its shortcuts and says which keys they begin with. fdash lists them in the settings beside its own, where the user can set others, also for the
phone alone, and tells you only the name of what was pressed. They stand at the screen, the viewer or the page in the manifest:

```jsonc
"screens": [{
  "id": "hello.notes",
  "title": "Notes",
  "shortcuts": [
    { "id": "find", "title": "Find", "keys": ["Ctrl+F"] },
    { "id": "next", "title": "Next note", "keys": ["N"] },
    // It has no keys until the user sets some.
    { "id": "clear", "title": "Clear everything", "keys": [] }
  ]
}]
```

An element with `shortcut` gets the keys, and they do what the element does. What has no element gets a handler beside the view:

```ts
const notes = screen(({ focus }) => {
  let isFinding = false;
  return {
    view: () => [
      isFinding && ui.textField("Find", { key: "find", shortcut: "find" }).bind(wanted),
      ui.button("Next", next, { shortcut: "next", disabled: isLast }),
      ui.button("Clear", clear, { shortcut: "clear", confirm: "Clear everything?" }),
    ],
    shortcuts: {
      find: () => {
        isFinding = true;
        return focus("find");
      },
    },
  };
});
```

- `shortcut` is for everything the user can press, change or go into: `button`, `checkbox`, `link`, `textField`, `numberField`, `select` and `filter`.
  - A button is pressed, a check box changes, and a link opens its page.
  - At a field, a `select` and a `filter` its keys put the focus there: into a text, which is selected, or on what is chosen now. There the arrow
    keys choose another in a `select`; in a `filter` they go from choice to choice, and Enter or Space chooses. Behind the "…" of a `menu` the dots get the focus.
  - fdash does all but pressing a button and changing a check box itself, at once, also while your plugin is busy or away, and opens a folded section around a field. Your code
    hears nothing of these keys. So give a field that shows its `shortcut`, and keep a handler of that name with `focus(key)` only for a field that is not there yet, as above:
    until your answer comes, the next letter would still go to a shortcut of the screen.
- fdash writes the keys into the tooltip or the menu and tells them to screen readers; never write them into a label.
- Give something dangerous a button with `style: "danger"` or `confirm`, not only a handler: fdash can recognise only those, and does not repeat them for a held key
  or press a `danger` one for a key from before the screen was drawn.
- An element goes before a handler of the same name. While its element is disabled or busy, or a dialog or details cover it, a shortcut does nothing, and
  fdash does nothing else with its keys either. In an open dialog only the shortcuts of its own elements work.
- An element that is not drawn, in a folded section or in details that are left out, is passed over: another element that shows, or your handler of that name, gets the
  shortcut. So the shortcut of a field that details cover does nothing, but in closed details that do not show it is your handler's. The main button and the digits of cards are chosen in the same way, and nothing
  that is covered is pressed: `done` takes the main button that shows, but Enter in a field does nothing while the nearest main button around the field is covered. The buttons in `empty` of a table count only while it has no rows, and one in its `menu` is pressed there or by its `shortcut`, never as the main button.
- `undo`, `redo` and `done` are shortcuts of fdash (Ctrl+Z, Ctrl+Y or Ctrl+Shift+Z, Ctrl+Enter), so use the names without the manifest. `done` presses the main
  button when nothing has that name. The manifest cannot declare them.
- Keys are written as `Ctrl+Shift+F`, `Alt+ArrowUp`, `F3` or `N`: the modifiers in the order Ctrl, Alt, Shift, Meta. A letter is the key that types it on the
  keyboard of the user, and so is a sign alone, such as `+` or `*`. A digit is the key that types it, with Shift where the keyboard needs that, or the key at its place, unless that types a sign that another shortcut has (`+` on the Czech key of 1); the one beside the letters is `0`, the other one `Numpad0`. On a Mac Cmd is `Meta`. The browser keeps some keys, such as Ctrl+W and Ctrl+T; do not begin with those.
- **Who gets a key**: a field with the focus keeps what is typed and what edits its text (with Ctrl: A, C, V, X, Y and Z), so a shortcut without Ctrl, Alt or a
  function key does not work there. Of the Enters a field leaves only those with a modifier that a shortcut of the screen has now, such as Shift+Enter for the match
  before; any other one is `onSubmit` or presses the main button. A text of several lines keeps Shift+Enter, which begins a line, and Ctrl+Enter where it has `onSubmit`. A select and a table take Shift+Enter themselves, and a cell that is being edited takes every Enter. The Enter of the keypad is `Enter`, unless a shortcut has `NumpadEnter`, and so it is in the lists of fdash. A few keys are always fdash's and refused in the manifest: Escape, Tab, Shift+Tab, Enter, Space, the menu key, Shift+F10 and Alt+F10.
  Then come tables and cards with the keys they walk with, then your shortcuts, then the digits 1 to 9 of cards pressed elsewhere in the screen, then the shortcuts of
  fdash.
- Shortcuts work while the focus is in the screen, also after your view disabled or removed the element that had it. Two screens may use the same keys, but two shortcuts of one screen that begin with the same key are refused.
- `await focus(key)` puts the focus into the field with that `key` once and selects its text: a field that the same handler brings into the view, too. Said in the function
  given to `screen`, it is for the first view. It throws when there is no such field that can be used, and does nothing when the user went on to something else, or into a text field after what your code answers.

A page in a frame, a viewer too, names them the same way and says what they do. There are no elements that fdash could press, so each has a handler:

```ts
import { showShortcut } from "@fdash-app/plugin-sdk/web";

page.onShortcut("find", () => openFind());
page.onShortcut("matchCase", () => (isFinding ? toggleCase() : false)); // false: not now, the press goes on
showShortcut(page, findButton, "find"); // title "Find" becomes "Find (Ctrl+F)", also after the user changed the key
```

- The keys, who gets them and `undo`, `redo` and `done` are as above; the SDK decides it in the page. What a handler took reaches neither the page's own
  `keydown` listeners nor fdash. Without a handler, or when it answers `false`, the browser and fdash get the press. A held key calls the handler again and again.
- Never write a key into the page: it may be another one tomorrow. `page.shortcut(name)` has `text` for a tooltip and `aria` for `aria-keyshortcuts` where
  `showShortcut` does not fit; ask it again in `page.onContext`.
- Listen to `keydown` yourself only for what depends on the place of the focus, such as Enter in a field, arrows in a list or Escape in a dialog.

### Arranging a screen

```ts
const tools = () =>
  ui.menu([
    ui.button("Sort", sort),
    ui.button("Export", exportAll),
    ui.button("Help", help, { show: "never" }),
    ui.button("Add book", add, { style: "primary", show: "always" }),
  ]);

return () => [
  ui.header([ui.title("Books")]),
  ui.bar([ui.textField("Search", { kind: "search" }).bind(query), ui.spacer(), tools()]),
  ui.row([
    ui.column([shelves], { units: 10, hides: true }),
    ui.column([books], { shares: 2 }),
    book && ui.details(book.title, [facts, note], close, { of: book.id, open: isOpen }),
  ]),
  ui.line([ui.text(`${read} read`), ui.spacer(), ui.button("Undo", undo)]),
];
```

- **`row`** puts parts beside each other and **`column`** below each other, one inside the other as you like. Any part may stand in both. In a row each gets its
  share of the width, also a button; controls that follow each other closely are a `bar`.
- **`shares` or `units`** say how much room a part takes: so many shares of what the others leave (1 without a word), or a fixed number. Begin with `shares`, which fit every
  window; `units` are for a part whose content has a width you know, such as a list of short names. A unit is a
  line of text with the room around it: 22 px with a mouse, 30 px with a finger, 34 px in the comfortable density. They are from 1 to 200 and go in halves: 10.2 counts as 10, and the log says so. Down
  they are the least height, as a part grows with what is in it.
- **`line`** is 1 unit high, for a status, small buttons, progress, a picture and a [menu](#menus). **`bar`** is 1.5 units high, for all that and for fields, whose frame is too high
  for a line. You write no height for them, and a picture in them is as high as a line of text. A line does not wrap: its texts are cut first, then its menu hides what it may.
  Bars, lines and panels at the top and the end of a screen or a column stay in sight, and what is between them scrolls.
- **`spacer`** takes the room that is left, so what follows it goes to the other end: across in a row, a bar and a line, down in a column. Several share
  the room.
- **`panel(label, parts, onClose)`** holds controls for one thing, such as a search, with a button that closes them. Escape closes the panel the focus is in, else the last one, before it closes details that lie over the list or a viewer; a dialog closes before a panel in it. Call
  `focus` with the key of its field in the handler that opens it; what the user opened it with has the focus again afterwards.
- **`details(title, parts, onClose, { of, open })`** in a row show what was chosen in the others. `of` says which record they are of ([Details of a row](#tables)). `actions` are small buttons at the title, such as "Previous" and "Next": with an `icon` they are that icon alone, as in a [menu](#menus). They keep the focus when the details become others.
  They stand beside the others where each part has its room (12 units, or its `atLeast`), and else cover the whole screen; with `open: false` they are left out then.

**Borders the user may move.** A border is fixed unless you put a `ui.splitter()` between two parts of a row or a column:

```ts
ui.row([ui.column([shelves], { units: 10 }), ui.splitter(), ui.column([books], { shares: 2 })]);
```

- The sizes in the view are where the border begins, and `atLeast` is how small a part gets: 12 units across and 6 down without it. A double click or Enter puts the border back.
- fdash keeps its place as a share as long as the tab is open, so it holds in a window of another width, and your plugin does not hear of it. Nothing is stored:
  the next tab, or the page loaded again, begins with your sizes.
- In a column the splitter stands between two of `row`, `column`, `table` and `textView`: the others are as high as what is in them, so there is nothing to share. Beside those it is not there, and neither where the parts of a row stand below each other
  or one of the two is left out. What was kept waits for it.
- **To have it remembered** or to change it yourself, bind it to a `state`, as a field: `ui.splitter().bind(look.width)`. Only a state of `remembered` keeps it for good. The value is what the part before the border has of the two, in percent (1 to 99), and
  counts in place of their own sizes. It changes once, when the user lets go or stops pressing the arrow keys. Set it to offer widths of your own. A double click or Enter
  puts it back to what the state began with, also when another value is remembered. fdash then keeps nothing for this border. Where the part between two such borders gives room to one of them, both have another
  percentage, and both states change: bind both.
- With `value` and `onChange` in place of `bind` a double click does nothing, as only you know the beginning. Set the value first, then save it, as with a field, or the border goes back while your plugin waits.
- Give each a `label` when a screen has several ("Width of the shelves"), for those who hear the screen.
- A splitter is known by its place in the list, as every part is. `isOpen && part` keeps the places of what follows. When the list itself changes, such as one made with `map`, give the
  splitter a `key`, or the user finds another border moved.

**When a bar lacks room**, texts in it are cut first, then its menus hide what they may, then fields get narrower, and what still does not fit goes onto a second
line. A button that stands in the bar itself is always seen, so put more than one or two into a `ui.menu`. The label of a field in a bar shows only while the field is empty, and what is
wrong with it stands below the bar. A bar measures itself, so it works the same in a narrow column. Give a bar a `label` when a screen has several
(`{ label: "Tools for the shelves" }`), for those who hear the screen.

**Little room.** Where the parts of a row do not fit beside each other, those with `hides` go first, then details cover the screen, and then the others stand below each
other. A part needs 12 units, or what you give as `atLeast`. For another arrangement altogether:

```ts
const search = ui.textField("Search", { kind: "search" }).bind(query);
const topic = ui.filter("Topic", topics).bind(chosen);

ui.byRoom({
  wide: [ui.bar([topic, search, ...tools])],
  narrow: [ui.bar(tools), ui.bar([topic, search])],
});
```

- A dialog is 22 units wide at most, so it always has little room.
- fdash takes `narrow` where the place has less than 24 units (528 px with a mouse, 720 px with a finger). It goes by the room and not by the device, so half of a small window gets it
  too, and your code does not hear which one shows.
- **Put the same part into both**, made once as above or with the same `key`. Then what is typed, the focus and the place in it go along when the room changes.
- One place needs one `byRoom`: two beside each other are decided each by itself, and a part cannot stand in both of them.
- Both arrangements count towards the number of elements.

### Tables

```ts
ui.table("Contacts", contacts, {
  rowKey: (contact) => contact.id,
  columns: [
    { title: "Name", value: (contact) => contact.name, sort: true },
    {
      title: "Phone",
      value: (contact) => contact.phone,
      narrow: "below",
      onEdit: (contact, typed) => {
        contact.phone = typed;
      },
    },
  ],
  actions: (contact) => [ui.button("Call", () => call(contact))],
  empty: "Nobody yet.",
});
```

- Give all rows; fdash asks for those in view. `rowKey` is a lasting text or number, never the index. For a file use the `key` it came with.
- A handler gets the row. Compare rows by their key: after an `await` they may be other objects.
- **Edit** with `onEdit`: Enter, F2 or typing begins, Tab goes to the next cell, and what is pasted from a spreadsheet goes into several.
  `editable(row)` leaves cells out. `onEdited(rows)` runs once after each step of the user: the place to save, or to keep a step to undo.
- **Select** with `selected(row)` and `onSelect(rows, isSelected)`. Rows have boxes to tick; `selection: "rows"` selects as in a file list, and
  `menu` has the buttons for the selected rows. There a plain click selects its row alone, Ctrl and Shift take more, and a finger ticks boxes. `selected` answers `undefined` for a row that cannot be selected.
- **Widths**: `width: "wide"` for the column that matters most, `"fit"` for short ones. Every column keeps a width it can be read in. Nothing is cut while there is room for all that the columns show. When there is not, texts are
  cut in the columns that share the room, then in `fit` columns, then columns go: those with `narrow: "hide"`, then those with `narrow: "below"` (they stand on a second line), then the others, which stand
  below too. The last one goes first, and the first column always stays, so put what names the row there.
- **Groups**: `{ groups: [{ key, title, info, rows, collapsed, onCollapse, actions }] }` in place of the rows. A heading selects its whole group. Sorting stays
  within a group.
- **Details of a row**: write `ui.row([table, current && ui.details(title, parts, onClose, { of: current.id, open })])` and set `current` in `onCursor`. Set `open` only in
  `onOpen`, and back to `false` in `onClose`: with little room the details cover the list, and moving the cursor should not do that.
  fdash uncovers the list itself as soon as the user goes back, before `onClose` has answered.
- **`of` says which record the details are of**: the key of the row, or the keys of all rows they are of (`chosen.map(({ id }) => id)`, in any order). What
  is typed before the details of the next row are here goes into that row once they are; what comes too late for its own record never goes into
  another one, and fdash says so with the text. Set what `of` is made of at once in `onCursor` and `onSelect`, before any `await`; the log of the plugin warns otherwise.
  What is typed in the moment after a button that leads to another record by itself is told as not stored, because nobody knows whom it was meant for.
- **`of` must not contain what is edited.** A file whose name the user types keeps its path as it was read, not as it will be: with a new `of` after each letter
  the fields are those of another record, so the user is thrown out of them. The log of the plugin warns when typing changes `of`. The same goes for `rowKey`.
- Fields of a record in a dialog or in the screen itself need the same: put them into `ui.step(record.id, parts)` when the record can change under the user.
- What a table costs was measured with 100,000 rows sorted by a column: about 430 ms for the first sort, then 20 to 45 ms for a step of the user. Rows that
  come from a new array each time are compared again, so keep them in a variable.
- When the user answers a row and it no longer fits the filter, leave it there until they choose the filter again. A row that jumps away under
  the cursor makes them lose their place.

### Tasks, plans and files

A screen changes no files. It starts a [task](#tasks), which may propose a plan, and fdash asks the user ([or not](#changes-without-the-preview)).

- `await runTask(id, input, title)` starts one and waits for its end, so the button is busy; it throws when the task failed.
- `task = await startTask(id, input, title)` answers at once, for `ui.progress(task)`; wait with `await task.done`. A task has no result: let it write to `kv` and read
  that after it.
- `cancelTask(jobId)` cancels a task of your plugin. The job of a plan belongs to the user and is refused with `NOT_FOUND`: what the user interface refuses has the codes of the core, not [those of the functions](#errors).
- `onPlan((planId, state) => ...)` says what became of the plan: its preview is `shown`, it is `waiting` or `closed`, or its job is `started`, also [without a preview](#changes-without-the-preview). `onJob` hears of all jobs of the plugin.
- `files` are the marked ones, as for a page; `openFile` [reads one](#files-in-a-screen). `chooseFiles()` lets the user choose a folder, `showFile(path)` puts the cursor on a file in the other panel, and
  `onFilesDropped` hears of files dragged onto the screen. `chooseFiles`, `showFile` and `openSettings` take the user elsewhere, so they are refused with an
  error while the user is not in the screen.
- The user may move the screen to a window of its own and back. You need not do anything: the screen goes on where it was, and previews, questions and
  progress show in that window. `showFile` needs the main window, so there it is refused with an error, which fdash shows at the button. `openSettings` opens the settings in the main window, which comes to the front only right after a press of the user.

### The header

The header of the tab is a bar that you fill. Without it there is none:

```ts
ui.header([ui.title(file.displayName), ui.spacer(), tools()]);
```

- Write it once, in the list of the screen itself, not inside another part. It stands on top wherever it is in the list. An empty one counts as none.
- It is 1 unit high, with a finger too, whatever is in it. A finger hits its buttons over that height and 44 px to the sides, as in the row with the path.
- **`title`** is cut first when there is little room, down to about 12 letters, and has the whole text as its tooltip. Then menus hide what they may and fields get narrower. A header never wraps, so put
  buttons into a menu, or the last part is cut off in a narrow panel.
- **It takes what a bar takes**, fields too, and need not have a title:

  ```ts
  ui.header([ui.textField("Artist").bind(artist), ui.numberField("Year").bind(year), ui.spacer(), tools()]);
  ```

  What is wrong with such a field stands below the header.
- The tab keeps its name in any case: that of the file, or the `title` of the screen in the manifest. So it has one for those who hear it, with or without a header.
- fdash puts nothing of its own into the header of a tab in a panel. "Open with…" (on a tab with a file) and "Move to a new window" are in the menu of the tab, and so is "Plugin settings", which opens the page of your plugin in the settings.
- **In a window of its own** the header is also the title bar. That strip is always there: without a header of yours it has the name. Before it fdash puts the button of the tab's menu, and at its end "Attach back". The user moves the
  window by the free places of the header, and never by a button or a field. So keep a title or a spacer in every header, or nothing is left to move it by.
- A [page in a frame](#pages-in-tabs) cannot fill the header yet: there fdash writes the name.

### Menus

`ui.menu` is a row of actions that knows how to do with little room. It is a part like any other: put it into the header, a bar, or anywhere on the screen, more than once if you like.

```ts
const tools = () =>
  ui.menu(
    [
      ui.button("Find", find, { icon: "search", show: "always", open: isFinding, shortcut: "find" }),
      ui.button("Reload", reload, { icon: "refresh" }),
      ui.checkbox("Wrap", { show: "never" }).bind(wrap),
      ui.separator(),
      ui.select("Encoding", encodings(), { show: "never" }).bind(encoding),
    ],
    { label: "Tools for the text" },
  );
```

- It is as wide as what is seen of it, so a `ui.spacer()` before it keeps it at the end of the line. What it hides leaves its room to the title and the spacer.
- **`show`** says where an action stands: `"always"` in sight, `"never"` only behind "…". Without it, it is seen while there is room, and the last ones go behind the dots first.
  The main button is no exception: give it `show: "always"`.
- Buttons, check boxes, selects, filters and links may stand in it. Behind the dots a check box has a tick, and a select or a filter is an entry that opens its choices.
- **`icon`** shows a button or a check box in a menu, and a button at the title of a section or of details, as that icon alone, with its label as the tooltip and for those who hear the screen. Behind the dots, and for a button anywhere else, the icon stands before the label. In a row of a table the button shows its label alone. You name what it means and fdash draws it: `search`, `goTo`, `previous`, `next`,
  `add`, `edit`, `delete`, `save`, `refresh`, `undo`, `redo`, `copy`, `download`, `settings`, `info`.
- **`open`** is for a button that opens something on the screen, such as a `ui.panel`, and closes it when it is pressed again: say whether that is open now. The button looks pressed meanwhile. When its shortcut
  is also that of a field in what it opened, the keys go to the field while it is open.
- A `separator` is a line between two groups, seen behind the dots only.
- `label` names the menu, and so the dots, for those who hear the screen. It is worth it where a screen has several.

### Files in a screen

`openFile(path)` of the screen opens a file for reading, with the capability `files.read` and `permissions.fs: "read"`. It is the
[opened file](#reading-files) of tasks with what a screen needs besides:

```ts
const picture = screen(async ({ files, openFile }) => {
  const item = files?.[0];
  if (item === undefined) return () => [ui.text("Choose a file first.")];
  const file = await openFile(item.path);
  // A PNG begins with its signature and has its width and height in the bytes 16 to 23.
  const signature = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
  const readSize = async () => {
    const bytes = await file.read(0, 24);
    if (bytes.length < 24 || signature.some((byte, at) => bytes[at] !== byte)) return "Not a PNG";
    const numbers = new DataView(bytes.buffer, bytes.byteOffset, bytes.length);
    return `${numbers.getUint32(16)} x ${numbers.getUint32(20)}`;
  };
  let size = await readSize();
  file.onChange(async () => {
    if (file.problem === undefined) size = await readSize();
  });
  return () => [ui.text(file.problem?.message ?? size)];
});
```

- `openText(file)` gives [its text](#text), so do not decode bytes yourself. After a change, call `lines()` again. A text that the user reads is a [`ui.textView`](#texts-in-a-screen), which
  follows the end of a log by itself.
- `size` and `modifiedAt` are how the file was when it was opened. With a listener they are how it is now: it stays the same opened file.
- `onChange(listener)` hears that the file grew, that another took its place, that it vanished or came back. While it cannot be read, `problem` says why, such
  as the code `notFound`, and `size` and `modifiedAt` stay as they were last; `problem` ends by itself when the file is back.
- fdash looks at the file about once a second, less often when the disk is slow to answer, and only while the user sees the screen. What changed meanwhile is
  told once, as soon as they see it again. A change within the file that leaves both its size and its time as they were is not noticed.
- Each file is looked at for itself. When a disk or a share hangs, its files say nothing until it answers, neither news nor a `problem`, and the others go on;
  eight files that hang silence them too.
- Without a listener fdash looks at nothing. A listener on a file of a disk that would go to sleep may keep it awake while the screen is seen, so listen only
  where the user expects news.
- `close()` ends the listeners and the reads of this file, also those that have not heard of a change yet; closing the screen does it for all. Reading a closed file fails with `cancelled`.
- fdash asks at every read and every look whether the plugin and the user may read the file, so one that opened may be refused later.
- A screen opens files by their path; a folder is refused with `invalidInput`. It does not list folders: use a task for that.
- In Rust it is the same with `cx.open_file(&path)`, `open_text(&file)`, `file.modified_at()`, `file.problem()`, `file.on_change(&cx, |this| ...)` and `file.close()`.

### The screen of a viewer

`viewerScreen` is a screen that shows a file. F3, "Open with…", a tap, the default viewer of a type, the name of the tab and a window of its
own work as for any viewer:

```ts
import { state, textView, ui, viewerScreen } from "@fdash-app/plugin-sdk/screen";
import { openText } from "@fdash-app/plugin-sdk/server";

export const notes = viewerScreen(({ file, viewer, savedState }) => {
  let shown = file;
  let view = textView(openText(shown));
  const saved = savedState({ remark: state("") });
  return () => {
    const { previous, next, position, count } = viewer.around();
    const step = (label: string, to: typeof next) =>
      ui.button(
        label,
        async () => {
          if (to === undefined) return;
          shown = await viewer.show(to);
          view = textView(openText(shown));
        },
        { disabled: to === undefined, shortcut: label.toLowerCase(), repeats: true },
      );
    return [
      ui.header([ui.title(shown.displayName)]),
      ui.bar([step("Previous", previous), step("Next", next)]),
      ui.text(`${position ?? "?"} of ${count ?? "?"}`),
      ui.textView(view, { label: shown.displayName, wrap: true }),
      ui.textField("Remark").bind(saved.remark),
    ];
  };
});
```

```jsonc
"permissions": { "fs": "read" },
"contributes": {
  "viewers": [{ "id": "hello.viewer", "title": "Notes", "screen": "hello.notes", "extensions": ["note"], "reads": "text" }],
  "screens": [{
    "id": "hello.notes",
    "title": "Notes",
    "shortcuts": [
      { "id": "previous", "title": "Previous file", "keys": ["PageUp"] },
      { "id": "next", "title": "Next file", "keys": ["PageDown"] }
    ]
  }]
}
```

- `file` is an [opened file](#files-in-a-screen) already, with `size`, `read` and `onChange`. A file that is gone when the
  screen opens, as after a reload, has the reason as its `problem`, and the steps work. When it may not be read, your code does not run: fdash says why and offers to try again.
- `viewer.around()` tells the files around the shown one in the list the user came from, as it is now: its order, its filter, and only files that this viewer
  opens. The view runs again when that changes. The first drawing knows them already when the user came from the list; after a reload of the page they are told a
  moment later. When the shown file is deleted, `previous` and `next` still lead to its old neighbours.
- `viewer.show(to)` opens another file, closes the one before and names the tab after it. Draw what it answers. A file that
  is gone or may not be read is shown as well, with the reason as its `problem`: draw that instead of the content (a `ui.textView` does it by itself), and the user goes on from there. Only files of
  the folder the viewer was opened in can be shown; any other is refused at once with `permissionDenied`. What `savedState` held was about the file before, so its states are as in the beginning again.
  What the user did to something of the file before, before they saw the new one, is refused, and they are told so, with the text they typed: in fields with their Enter, cells,
  selected rows, chosen cards and moved borders, and with buttons that ask first or have the style `danger`, or did so for that file. The rows of a list or table count as one here: a late press in a row can be refused because the same button asked first in another row. A refused text does not stay in the field either. What only steps counts, as every other button and shortcut may, and so does an element bound
  to a state of `remembered`, as that is the user's. One with `value` and `onChange` never counts as the user's, whatever its handler changes.
- **Call `viewer.show` first of all in the handler,** as above. Then a user who presses "Next" three times gets three files further: a button is not busy during
  such a step, and the last press wins. Up to 50 files further are known without asking, more than anybody presses while one file opens. After a jump
  further than that, such as to the last file, `previous` and `next` are `undefined` until fdash has answered. The steps before it end with the error `cancelled`, which the user does not see.
- **Replace what is of the file before in the same moment,** as the view above: right after `show` and before anything else that waits. What you read yourself you clear there. The screen is drawn while you read,
  and would show the old content under the new name.
- **Give the steps `repeats: true`,** beside their shortcut: then the user leafs on while they hold the key ([below](#held-keys)).
- **Tab leads to the other panel,** as in every viewer. In a dialog, and in a row that has a field, it goes to the next control. So give every
  button of a viewer a shortcut, as you would in a page: without one the keyboard reaches it only through the controls before it. Leave the way back to fdash.
- **The focus** goes to the first list or control, as in any screen, but never to a button that is the first only because those before it are disabled: then the
  screen itself has it, so that Enter does not press "Delete" at the first file. Shortcuts work from there.
- While the plugin starts again after a crash, or fdash cannot be reached, the last drawing stays as it is, not dimmed, and fdash says so after a second. Only what needs
  the plugin rests: buttons, also in menus, cards, shortcuts, sorting and ticks, and files dropped on it are refused. Scrolling, folding, closing a dialog and typing go on, and the plugin gets what was typed afterwards. When the screen cannot be opened again, the reason and "Retry" stand below the
  drawing. A plugin that fdash switches off after repeated crashes loses its tab as one that the user disables. The screen is opened again with its file and what it saved.
- fdash may open the viewer by the name of a file while it still looks at the content, and take it away again unseen. Your code runs then and may read; its calls
  to the user interface that change something or tell the user something wait. **`kv.set` and `saveSettings` do not wait:** they take effect at once, also when it
  turns out to be the wrong viewer. So store nothing just because the screen was opened, only after the user did something.
- Give an ending that no plugin knows a [file type](#manifest-reference) of your own (`contributes.fileTypes`), and name it in `fileTypes` of the viewer. Without one a file
  that looks like text opens in the text viewer.

### The screen of an editor

An editor is declared under `contributes.editors` and has the shape of a viewer with a screen: the same `viewerScreen`, found by the
same file types, extensions and MIME types (since plugin API 0.7.2). A page cannot be an editor.

```jsonc
"contributes": {
  "editors": [{ "id": "hello.editor", "title": "Notes editor", "screen": "hello.edit", "extensions": [".note"], "reads": "text" }],
  "screens": [{ "id": "hello.edit", "title": "Notes editor" }]
}
```

- F4 ("Edit") opens the file's editor, F3 its viewer. "Open with…" lists the two apart, and "Always use" of an editor leaves the choice of
  the viewer as it was. While no editor is installed fdash shows nothing of editing.
- In a viewer's tab the editor takes the viewer's place, at the place of the file that the user had in its text; you do nothing for it.
  There F3 shows the viewer, and F4 goes back to the list.
- What the user edits in it is [`ui.textEdit`](#texts-to-edit). fdash keeps it and saves it; your screen says what stands around it.
- When the content of a file is of a type that no editor opens (a picture named `.txt`), F4 opens nothing by itself: "Open with…"
  then lists the editors of the name, and yours says what it finds.
- fdash itself lists the files with unsaved changes ("Unsaved changes" in the app menu); Open there is F4 on the file.
- The built-in [`text-editor`](../plugins/text-editor) is such a screen, in Rust.

### Held keys

A held key counts once in every described screen, however often the keyboard says it. With `repeats` it counts again and again, each time once the
handler is done, so nothing goes on after the key was let go. The key has to be pressed in the screen first: one held since before it opened does nothing.

```ts
ui.button("Next", () => go(next), { shortcut: "next", repeats: true });
return { view, shortcuts: { down: { run: () => scroll(1), repeats: true } } };
ui.textField("Find", { onSubmit: () => goTo(nextMatch), repeats: true }).bind(wanted); // beside onSubmit: a held Enter
```

Say it for steps through files, records or pages, which do no harm when there are ten of them. Leave it out where each press changes something, such as "Mark and go on". A
button with `confirm` or the style `danger` cannot have it: the types and `ui.button` refuse it, as a key held a moment too long would delete many things. In tests `view.shortcut("next", { held: 5 })` and `view.submit("Find", { held: 5 })` hold a key.

### Texts in a screen

`ui.textView` shows a text of any size: a file that the screen opened, or a text of your own. The user scrolls it, selects and copies. While the focus is on a button of the screen, End, Page Down and the arrows still move the one text that fills it.
fdash reads, decodes, searches and follows it by itself, and holds only what is around the place in view.

```ts
const file = await openFile(item.path);
const text = openText(file); // or openText("A text of your own")
const view = textView(text);
const follow = state(true);
const find = state("");

return () => [
  ui.bar([
    ui.checkbox("Follow").bind(follow),
    ui.textField("Find", { onSubmit: view.findNext }).bind(find),
    ui.button("Next match", view.findNext),
  ]),
  ui.textView(view, { label: item.displayName, wrap: true, follow, search: { text: find } }),
];
```

- Make the view once, beside the states. Several views may show one text, each at its own place; one view stands in one place of the screen.
- `wrap`, `lineNumbers`, `breakLinesAfter`, `encoding`, `follow`, and `text` and `matchCase` of `search` take a value or a `State`. The element only reads the state.
- `breakLinesAfter` is a length in bytes, from 1,024 to 16,384: a longer line is broken there, also without `wrap`. Without it that is 2,048, so that one very long line does not
  make scrolling slow. A line is laid out whole as soon as some of it is seen, so give more only for texts whose long lines are to be read in one row.
- **What you do with it**: `findNext()`, `findPrevious()`, `stopSearch()`, `findMatch(number)`, `goTo(byte)`, `goToLine(line)`, `goToEnd()` and
  `select({ from, to })` or `select(null)`. What you do before the view is on the screen waits until it is.
- **A button or Enter that needs no choice of yours**: give `view.findNext`, `findPrevious`, `stopSearch` or `goToEnd` to a button or `onSubmit` as it is, without calling it. Then fdash does it
  itself, also by the button's shortcut and while your plugin is busy; it waits until your plugin has answered what the user did before, such as the text they typed. `() => view.findNext()` is a
  handler of yours as any other: take it where you want to decide. In Rust: `.does(self.view.find_next())`.
- In a viewer make a new text and a new view for every file, after `viewer.show`. What you asked of the views before, such as a `goToLine` on its way, ends with `CANCELLED` then, and nothing they still find out is told of the new file.
- `goToLine` answers `{ line, lines }` once the view is there. A text with fewer lines goes to its last one. `lines` is how many it has, once fdash has counted all of them, which is always so at the last one; else it is absent.
  It rejects with `CANCELLED` when you or the user went elsewhere first (another act, a key, the wheel, `stopSearch`) or the view left the screen, which no button shows, and with `IO_ERROR` when the line cannot be read. While lines are counted for more than 0.3 s, `view.counting` is
  there, with its `percent` once that is known. Do not wait for it before you give the first view, as it is drawn after that.
- **How it is**: `view.place` (the first byte in view), `view.line` (the line at the top, with `lineNumbers`), `view.selection`, `view.search`, `view.counting` and `view.problem`. The screen is
  drawn again when one of them changes, a moment after the user stops scrolling.
- `ui.textPlace(view)` says where the user is, as fdash's own viewer does: "40 %, 12 MB", or the line at the top with `lineNumbers`. It keeps up with the scrolling without your
  plugin, so take it for a status line instead of `view.place`, which comes later. It is empty while the view is not on the screen, and may stand in several places.
- **How the text is**: `text.size`, `text.encoding`, `text.isBinary`, `text.hasBroken` (bytes that are no text) and `text.isSmall`, once a view shows it.
- **The encoding**: give what the user chose as `encoding`, and fdash leaves the choice to you:

  ```ts
  const encoding = state<ScreenTextEncoding>("automatic");
  ui.select("Encoding", encodings(), { show: "never" }).bind(encoding); // in a menu
  ui.textView(view, { label: file.displayName, encoding });
  ```

  `encodings()` has "Automatic", which fdash finds out, and all it can read. Then say yourself when the text may be read wrong: `text.isEncodingGuessed` is true while fdash has guessed, and `encodingName(text.encoding)` is what to call it.
  Without `encoding`, fdash draws a line above the text where there is a doubt (no UTF-8, bytes that are no text), with the choice in it, and keeps what was chosen with the tab.
  Either way fdash itself says that a file has bytes that are no text, or is no text at all.
- What the user chose goes before the `encoding` you gave to `openText`; `text.encoding` tells it, and `text.lines()` reads in it.
- Places are bytes of the file, not letters. A selection goes from its first byte up to but not including `to`.
- **A search** of a small text (`isSmall`) goes to the next match while the user types. A large one says `waiting` until `findNext` or another act asks for a match, so give the field
  `onSubmit`. `view.search.state` is `waiting`, `searching` (`percent`), `found` (`number` of `count`, once they are known; `isUncounted` when the counting was stopped), `notFound`, `stopped` or `failed` (`reason`). A search that
  takes less than 0.3 s is never told as `searching`. When a small text is replaced while its match is in view, or when nothing was found, it is searched again by itself. Leave `search` out when your row for it is closed: the match stays selected.
- **`follow`** begins at the end and stays there while the file grows, unless the user scrolls up; back at the end it goes on. fdash looks once a second while the text is seen, and
  every ten seconds when it could not be read ten times; then the user reads why, and `view.problem` has it. You need no `onChange` for it.
- A text of your own is changed with `text.set("...")` and has at most 256 KiB; the place stays as far as the new text goes. A longer one is refused with an error, and the text stays as it was.
- After `file.close()` what is loaded stays, and what is not says that the plugin closed the file.
- fdash says "Loading…" in the place of a text that takes longer than 0.4 s to come.
- Scrolling, selecting, copying and following need nothing of your plugin, so they go on while it is busy or gone. `focus(key)` takes the `key` of a text, too.
- In Rust it is the same with `text_view(&text)` and `ui.text_view(label, &view)`; a handler answers what it does with the view.
- fdash keeps the place in each text with the tab: it is there again after the page was loaded again. Save what your screen opened: `savedState`.

### Texts to edit

`ui.textEdit` is the text of a file that the user edits. fdash does what every editor needs: it keeps what is typed, also when the tab, your plugin or fdash itself ends,
undoes it, saves the file, marks the tab, asks before it closes and never writes over what somebody else changed. You say what stands around the text (since plugin API 0.7.2).

```ts
import { textEdit, ui, viewerScreen } from "@fdash-app/plugin-sdk/screen";
import { openText } from "@fdash-app/plugin-sdk/server";

export const draft = viewerScreen(({ file }) => {
  const edit = textEdit(openText(file));
  return () => [
    ui.header([
      ui.title(file.displayName),
      ui.button("Undo", edit.undo, { shortcut: "undo" }),
      ui.button("Redo", edit.redo, { shortcut: "redo" }),
      ui.button("Save", edit.save, { shortcut: "save", style: "primary" }),
    ]),
    ui.textEdit(edit, { label: file.displayName, wrap: true }),
    ui.line([ui.textPlace(edit), ui.text(edit.isSaving ? "Saving" : edit.isChanged ? "Changed" : "")]),
  ];
});
```

- **Your plugin never gets what is typed,** only facts: `edit.isChanged`, `isSaving`, `canUndo`, `canRedo`, `encoding`, `lineEnd`, `hasMixedLineEnds`, `line`, `column`, `size`, `search` and `problem`. The screen is drawn
  again when one of them changes. What is saved you can read as every file.
- **What is done with it** (`save`, `saveDirectly`, `undo`, `redo`, `toUtf8` and those of a view: `findNext`, `findPrevious`, `stopSearch`, `goToEnd`, and of an edited text alone `replace` and `replaceAll`) goes to a button as it is, without calling it. Then fdash does it at once, also while your plugin
  is busy or away. fdash disables such a button itself while it would do nothing, so write no `disabled` for that: what you know of the text is always a moment old. `goToLine(line)`, `goTo(byte)` and `select` are there as in `ui.textView`.
- **Replace** needs what comes in the place of what is searched: give `search` a `replacement` beside `text` and `matchCase` (an empty one removes), and `edit.replace` and `edit.replaceAll` to two buttons. fdash does the replacing: it changes the marked match and goes to the next one, or changes all of them as one step of undo, and keeps it like anything typed. After `replaceAll`, `edit.replaced` says how many there were, until the text or the search changes. A replacement that would make the text longer than 512 KiB changes nothing, and fdash says so. A `ui.textView` has no replacing.
- **`save` shows the preview** as every plan does. `saveDirectly` leaves it out, with `"permissions": { "changes": "direct" }` ([Changes without the preview](#changes-without-the-preview)). Your screen's `shortcuts` in the manifest name the keys: `{ "id": "save", "title": "Save", "keys": ["Ctrl+S"] }`. `undo` and `redo` are fdash's own names, with their keys.
- **fdash speaks to the user itself,** in a line above the text: another tab or window edits the file ("Edit here"), the file changed meanwhile ("Load the new version", "Keep my text"), there are unsaved changes from another time ("Continue",
  "Discard"), the encoding lacks a letter ("Change to UTF-8"), the text was not saved and why, fdash cannot be reached. Say none of it again.
- `edit.state` is `editing`, or why the text is only read: `elsewhere` (another tab or window has it), `readOnly` (you gave `readOnly`, or the file cannot be changed where it is) or `tooLarge` (over 256 KiB). It is `undefined` until the text is there. A text that is only read by your wish, for its place or for its size is that of `ui.textView`.
- `wrap`, `readOnly`, `encoding` and `search` take a value or a `State`. `readOnly` and another `encoding` take effect once nothing is unsaved.
- A text keeps its encoding and its line ends: only what was changed is written, and Enter writes the line end that the file has most of. `toUtf8` is for the user who wants it otherwise.
- Tab writes a tab, Shift+Tab leaves the text. The keys of a text field are the browser's in it (Ctrl+C, Ctrl+A, the arrows); function keys, Escape and the shortcuts of your manifest stay fdash's and yours.
- Only the text of a file can be edited, not one of your own.
- In Rust it is `text_edit(&open_text(&file))` and `ui.text_edit("Notes", &self.edit)`, with `ui.button("Save").does(self.edit.save())` and `self.edit.is_changed()`. What replaces is `.replacement(&self.with)` on the element, with `self.edit.replace()`, `self.edit.replace_all()` and `self.edit.replaced()`.

### Limits

| What                                                                               | At most                    |
| ---------------------------------------------------------------------------------- | -------------------------- |
| What changes on the screen in one step, and the input of a task (as JSON in UTF-8) | 512 KiB                    |
| Changes within a second                                                            | 200 (the SDK gathers them) |
| Elements of a screen, inside each other                                            | 2,000, 12 deep             |
| Items of cards, facts, snippets, buttons of a row, options of a `select`, `filter` | 1,000                      |
| Rows and columns of a table                                                        | 1,000,000 and 24           |
| Rows of one paste                                                                  | 2,000                      |
| Letters of a label, a title or a cell; of a field or a long text; of a key         | 1,000; 20,000; 8,000       |
| `savedState`; `remembered` of a screen, for each kind of device                    | 16 KiB; 16 KiB             |
| Files that `viewer.around()` knows on each side                                    | 50                         |
| A text of your own in `ui.textView`                                                | 256 KiB in UTF-8           |
| A file that `ui.textEdit` opens to edit; the text it grows to                      | 256 KiB; 512 KiB           |
| Files with a listener; opened or read at once (more wait up to 10 s, then fail)    | 32; 8                      |

Only the rows in view are sent, so a long table is no matter; a long list of texts is, and so is a task that gets thousands of paths. Let the task find them itself, or
put them into `kv` and give it the key. When a step shows too much, the screen stays as it was with the reason above it, a button whose task got too much says so,
and the log of the plugin has the size and the limit.

### What is refused, and why

**What is only unwise is advised, what is unsafe or cannot be drawn is refused.** Advice stands in the log of the plugin, once for each part, and the screen works: a filter with more
than seven choices, `units` that are no halves, a view that takes long. A refusal has one of these reasons:

| Refused                                                                               | Why, and what to do                                                                                                                                                                                                       |
| ------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Colours, sizes in pixels, fonts, CSS                                                  | The screen has to be readable in both themes, with a mouse and a finger, and in a renderer that is no browser. Say [what it means](#what-things-mean). What needs a look of its own is a [page](#pages-in-tabs)           |
| A link to anything but `https://`                                                     | Other addresses could run code or open a file of the computer                                                                                                                                                             |
| A picture from an address; an SVG in the store                                        | fdash asks no foreign server on behalf of a plugin, and an SVG can be made to stop the browser. Put it into `assets/`, or let a task store it as a PNG or the like ([Pictures](#pictures))                                |
| `chooseFiles`, `showFile`, `openSettings` while the user is elsewhere                 | They take the user to another place, which only the user may ask for. Call them in the handler of a button                                                                                                                |
| Escape, Tab, Enter, Space and the keys of the context menu as [shortcuts](#shortcuts) | Without them nobody at a keyboard gets out of the screen or presses a button                                                                                                                                              |
| `repeats` with `confirm` or `danger`                                                  | A held key would do many times what cannot be undone                                                                                                                                                                      |
| A field, a check box, a `select` or a `filter` in a `line`                            | Its frame is higher than a line. A `bar` takes it                                                                                                                                                                         |
| A second `header`, or one inside another part                                         | The tab has one strip for it. A `bar` stands anywhere                                                                                                                                                                     |
| Two parts, rows or columns with the same `key`; a `textView` in two places            | A press, a text or a place could reach the wrong one                                                                                                                                                                      |
| More than the [limits](#limits)                                                       | A plugin may be broken or hostile, and must not stop fdash. The step of 512 KiB is what really protects, so the lists have wide limits. A table has 24 columns, as more would stand on a second line that nobody can read |

Is something refused that you need, without a reason here? Then it is not built yet, so ask for it.

### Dialogs

`ui.dialog` stands in front of the screen, in whatever part you write it, also when that part is folded or left out where there is little room. Of several the last one is in
front. fdash writes the name of the plugin below it and closes it itself as soon as the user wants that; take it out of
the view in `onClose`, or it comes back with the next button they press. One that appears without a press of the user does not get the focus on its main
button.

### What survives

The variables are gone when the tab closes, and when the process of the plugin ends (an update, a restart, a crash). fdash opens the screen
again then. Say once what of it comes back, and for how long:

```ts
const { step, address } = savedState({ step: state("source"), address: state("") });
const look = remembered({ wrap: state(true), width: state(25) });
```

- **`savedState`** is where the user is: it comes back in the same tab, and goes with it.
- **`remembered`** is how the user likes the screen: it is there in every tab and after a week, for each user, for computers and phones apart. fdash stores
  each value under its name on the server, a splitter once the user lets go: together with what else changes within half a second, and at once when the tab closes. With two windows open the last change of each value wins, and a window that is open does not hear of the other.
  "Reset the view" in the menu of the tab, or "Reset" on the page of your plugin in the settings, takes the user back to how you begin.
- Neither is for the data of the user, which belongs into `kv`, nor for what they choose in the settings of the plugin.
- A value of another kind than the one you begin with, as from an older version, is left out. A choice that the bound `select` or `filter` does not have, as its list
  is not there yet or the choice is gone, is shown as the one you begin with. The kept one stays until the user or your code changes the state, and is shown once it is offered. Where one state is bound to two elements with different choices, each shows what it can, and the state has what the last one shows. Only what your view does with a value before that is yours to check: `lists[shown.get()] ?? lists.all`.
- Name all your states each time: fdash drops the value of a name that `remembered` does not have at the next change, also of one that you left out only this time, under a condition.
- A field that the user emptied stays empty: `state<number | undefined>(1965)` comes back as `undefined`, not as 1965. So does a `null`, unless the state begins with `null`.
- They hold texts, numbers, booleans, arrays and plain objects. A `Set`, a `Map` or a `Date` is an error when the screen opens.
- When the screen fails while it opens, "Begin anew" on the page with the error forgets both, `remembered` for this kind of device.

Each holds at most 16 KiB, and the user is told when it is more; put more into `kv`. Keep the `jobId` of work that must not run twice there and go on with `followTask(jobId)`. Its status is `unknown` when fdash
has forgotten it: look at what it did before you offer it again.

### Pictures

`ui.asset("logo.svg", { dark: "logo-dark.svg" })` is a file in the folder `assets/` of the package, `ui.stored("photo")` one that a task stored
with `kv` under that key as a `data:` URL (at most 64 KiB) of a PNG, JPEG, WebP, AVIF, GIF, BMP or ICO file (`data:image/png;base64,...`). An SVG file belongs into
`assets/`: a stored one is not drawn and counts as missing, as a small SVG from elsewhere can stop fdash for minutes. fdash loads the pictures in view and
never recolours them. Say with `pictures: "portrait"`
which room they get, or the rows move while pictures come.

### Testing a screen

`openScreen` opens it without fdash. Things are found by what the user reads, and an error says what is there instead.

```ts
import { createPluginHarness, openScreen } from "@fdash-app/plugin-sdk/testing";

const test = await openScreen(greeting, { kv: { name: "Ada" } });
await test.type("Your name", "Grace");
await test.press("Save");
expect(test.kv.get("name")).toBe("Grace");
```

- `rows()`, `element(type, label)` and `texts` say what shows; `open`, `edit`, `select`, `cursor`, `collapse` and `dismiss` do what the user does.
- `shortcut(name)` does what the keys of a shortcut do. Give `openScreen` the `shortcuts` of the manifest, and a name that is missing there is an error.
- `openScreen(shelf, { room: "narrow" })` shows the arrangement for little room of each `byRoom`; without it the test sees `wide`. `moveSplitter(40)` moves a border that has a value.
- With `harness: createPluginHarness(plugin, ...)` the tasks the screen starts really run in it, and both have the same `kv`.
- `changeFile("logs/today.txt", text)` writes a file as another program would, or removes it with `undefined`, and the listeners of the screen hear of it. The
  files are those of the `harness`.
- `file: "notes/a.txt"` opens a `viewerScreen` with a file of the harness, and `list` says which files the user sees around it, in their order. Without it these are
  all files of the folder by name. `changeList(files)` is another order or filter.
- `onCall` answers what the screen asks of fdash, such as `chooseFiles`; what it throws the screen gets as an error.
- `seeText({ place: 40 })` and `seeEdit({ isChanged: true, line: 2 })` say how a text on the screen is, as fdash would. What the screen itself did with a text is in `test.calls`; what a button does with it stands at the button (`act`).
- `openScreen(greeting, { state: test.state })` is the screen after a restart, and with `remembered: test.remembered` it is opened again later. No test waits for a clock: `pass(ms)`.

### In Rust

The crate `packages/fdash-plugin-sdk` has the same elements, calls and limits, and a test harness of its own. Its README has an example and a table of what is
written differently, and `samples/` beside it has the samples of the TypeScript SDK. The [screen of a viewer](#the-screen-of-a-viewer) takes its file from
`cx.viewer()?`, which has `file()`, `around()` and `show(&to).await`; [`repeats`](#held-keys) is `.repeats()` at a button, at a shortcut and after `.on_submit(...)` of a field.

### Looking at a screen

Write down which screens to show with which data; a sample is what `openScreen` takes, so a test can use it too:

```ts
import type { ScreenPreviews } from "@fdash-app/plugin-sdk/testing";
import { greeting } from "./greeting.ts";

export const previews = {
  Greeting: { screen: greeting, samples: { empty: {}, "a name": { kv: { name: "Ada" } } } },
} satisfies ScreenPreviews;
```

`pnpm preview:screens <that file>` in a checkout of the fdash repository shows them in the browser, drawn by the web app's own components, with a
choice of the sample, the theme and the size. It draws again after each save. Tasks run in the `harness` of a sample, or are answered by its
`onCall`. Pictures from `assets/` are not shown yet. There is no preview without the checkout yet.

Larger examples are in `packages/plugin-sdk/src/screen/samples/` of the fdash repository.

## WebAssembly plugins

Server code may be a WebAssembly component instead of JavaScript (OQ-6, ADR-0037), written in Rust
or any language that builds components. fdash runs it in the same plugin host and job sandboxes,
with the same handshake, capabilities, calls, limits and crash handling as a JavaScript plugin;
the rest of fdash cannot tell them apart. Pages stay HTML and JavaScript. fdash's own plugins with server code are
such components (`plugins/`); the example in JavaScript is `templates/plugin`.

**The interface** is the WIT package `fdash:plugin@0.7.2` in `packages/contracts/wit` of the fdash
repository, the same definition the SDK's TypeScript types are generated from. A component imports
any of the host interfaces of the world `base` (`log`, `kv`, `settings`, `files`,
`outputs`, `job`, `http`, `bytes`, `screen`), exports `lifecycle` and the guest interfaces it contributes:

```wit
package acme:word-count;

world plugin {
  include fdash:plugin/base@0.7.2;
  export fdash:plugin/commands@0.7.2;
  export fdash:plugin/tasks@0.7.2;
}
```

**Building with Rust** (`wit-bindgen` 0.64.1, the target `wasm32-unknown-unknown`, `wasm-tools`):

```sh
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown
wasm-tools component new target/wasm32-unknown-unknown/release/word_count.wasm -o dist/plugin.wasm
```

with `crate-type = ["cdylib"]` and `wit_bindgen::generate!({ inline: "<the world above>", path:
"<fdash>/packages/contracts/wit", generate_all })`. A complete example is
`tooling/wasm-test-plugin` in the fdash repository (a command and task plugin with file streams,
progress, questions and kv). In the manifest:

```json
"entry": { "server": "dist/plugin.wasm", "runtime": "wasm" }
```

The template's `npm run package` packs it like any file under `dist/`.

fdash's own plugins in Rust are written with the crate `packages/fdash-plugin-sdk` (Apache-2.0), which hides the bindings
and has helpers for streams, files and errors; its README has an example, and `plugins/checksum` is a whole plugin. The crate
is not published yet and may still change. Its bindings read the WIT beside it (`packages/contracts/wit`), so a copy of
its folder alone does not build, and as a member of the workspace `plugins/Cargo.toml` it takes versions from there. Until it is published,
write against the WIT with `wit-bindgen` as above.

**What a component sees:**

- WIT types as the bindings of its language. `json` values are JSON text (parse and serialise them
  yourself), 64-bit integers are integers (fdash refuses values above 2^53 on the wire), paths are
  the flat `vfs-path` with `path-segment` names, never OS paths.
- Functions are asynchronous (`async func` in the WIT, `async fn` and `.await` in Rust): the ones you
  export, and every host call with a result. Work that goes on after the answer, such as the bytes of
  `vfs.read`, is a task of its own (`wit_bindgen::spawn_local`, feature `async-spawn`). Bytes come
  through `bytes.read` and `bytes.write` on stream ids, as for JavaScript.
- Expected failures are the `err` case of a result: return `plugin-error { code, message, details }`
  and fdash shows the message; a failed host call returns its `plugin-error`.
- No WASI: build for `wasm32-unknown-unknown`. A component importing anything outside
  `fdash:plugin` (clocks, files, random, environment) is refused at load, as is one built against
  another package version.

**Limits and differences:**

- Calls overlap wherever they wait, as in a JavaScript plugin: between reading a stored value and
  writing it back another call may run. Code that does not wait runs alone, and holds up the others.
- A trap (a Rust panic, `unreachable`, out-of-bounds memory) ends the plugin process: fdash counts
  it as a crash, restarts the host after a backoff and disables the plugin after repeated crashes,
  and a task fails with reason `crashed`. Return errors instead of panicking.
- Cancellation arrives as `cancelled` errors of host calls: of those that wait, or else of the next one. Later
  calls are served again, so that you can clean up. A long computation without host calls
  is ended by the call timeout or the job's cancel, which kills the process.
- All calls of a WebAssembly plugin that wait may together carry at most 64 MB, and at most 10,000 may wait. The
  values of one call or one answer may take 256 MB as fdash counts them, about four times their text: enough for a plan
  of 50,000 moves between folders six deep. More ends the process as a crash. The core counts the values of a
  message too, in its own way and for a plugin in JavaScript as well, and ends a plugin whose message has over 256 MiB of
  them: the call fails and says to select fewer items. The same plan between folders eight deep, 58 MB of JSON, is too large for it. It may have 1,024 outgoing streams open.
  Write a large result in pieces of about 256 KiB and wait for each: with pieces of 1 MB, 64 writes that wait at one
  time already use up the 64 MB.
- fdash compiles a component once after each start of the server, in the background (ADR-0042).
- The SDK's test harness (`@fdash-app/plugin-sdk/testing`) runs JavaScript plugins only; test a
  component's logic with your language's tests and the component through a local fdash.
- Panic messages are not shown (`panic = "abort"` on `wasm32-unknown-unknown`); log with
  `log.write` before returning an error.

## Testing with the harness

`@fdash-app/plugin-sdk/testing` runs your server module in memory with the harness playing fdash, so
contract tests need no fdash, processes or disk:

```ts
import { createPluginHarness } from "@fdash-app/plugin-sdk/testing";
import manifest from "../manifest.json" with { type: "json" };
import plugin from "./server.ts";

const h = createPluginHarness(plugin, {
  manifest, // validated as fdash does, its `api` range against the SDK; ids and permissions enforced
  files: { "notes/a.txt": "one two", "notes/empty/": "" },
  settings: { apiKey: "test" },
  http: (request) => ({ status: 200, body: '{"title":"Alien"}' }),
  answer: (question) => ({ choice: "yes" }),
  chunkSize: 4, // streams arrive in chunks of at most 4 bytes
});

await h.hello("task"); // the handshake; rejects on a missing capability
await h.command("word-count.count", { selection: [h.path("notes/a.txt")] });
await h.task("count", input);
const mount = await h.mount("zip", zipBytes, "a.zip"); // then mount.list(""), mount.read("a.txt")
await h.operation("pack", { inputs: [h.path("notes")], outputs: [h.path("out.zip")] });
h.messages; // every call both ways, in order (stream calls left out)
h.progress;
h.logs;
h.kv;
h.written;
h.writtenText("out.zip");
h.folders;
h.cancel(); // aborts the calls in progress, as a cancelled job
```

Paths are in the fake root `test` (`h.path("notes/a.txt")`). Given the manifest, the harness
invokes only declared commands, refuses file access without `permissions.fs: "read"` and HTTP to
hosts outside `permissions.network`; without `http` or `answer` handlers those calls fail with
`unsupported`. The settings then have the defaults of the manifest, and a
field it does not declare or a value it does not take fails the test; `h.settings.get()` is what the plugin reads and
`h.settings.choose(values)` what the user chose. A screen opened with `openScreen(screen, { harness: h })` shares them, and
`test.settings` shows what it saved; each screen open on a harness hears of a change. Its key-value store has fdash's limits: a key of 1 to 256 UTF-16 units, a value of at
most 64 KiB of JSON. The harness offers every capability the SDK knows unless `capabilities` says
otherwise; fdash offers all but `columns` today. `textBytes` and `bytesText` convert UTF-8. The
template's `src/server.test.ts` is a complete example.

## Building, packaging and installing

Plugins are built with Vite (ADR-0035), like fdash's built-in plugins:

- `vite.config.ts`: a library build of `src/server.ts` into `dist/server.js`, one ES module with
  the SDK bundled in, target ES2024.
- `vite.ui.config.ts`: the SDK's `pageViteConfig()`, an app build with `root: "ui"`, `base: "./"`
  into `dist/ui/`, with `modulePreload: false` (the page may load scripts from its own files only)
  and the SDK's page files copied next to the page.

`npm run build` runs both. `npm run package` (`scripts/package-plugin.mjs`)
checks the manifest as the harness does (the same rules as fdash) and that every file it names exists, and writes `<id>-<version>.fdplug` with
`manifest.json`, `dist/`, `icons/`, `assets/`, `README.md` and `LICENSE`; sources and tests stay
out. Install it on the plugins page as described [above](#from-zero-to-an-installed-plugin).
Install refuses a package whose manifest is invalid, whose `api` range fdash does not implement,
whose component was built for another version of the plugin API,
which needs a capability fdash does not offer, whose id is a built-in plugin's, or whose version
is installed already.

## Versioning and compatibility

- **Your plugin** follows semver in the manifest's `version`; install and upgrade need a new
  version. The manifest is the only place for it (fdash reads it at install and start, and the
  package's name carries it); the template's `package.json` has none, and fdash's built-in plugins
  are checked to have none (`plugin-pages.test.ts`).
- **The plugin API** is what fdash guarantees to plugins: the server interface (`fdash:plugin`), the messages of
  pages, the manifest's meaning. It has one version (`PLUGIN_API_VERSION`, 0.7.2) and is experimental
  (`PLUGIN_API_STABILITY`) until 1.0. The version of fdash says nothing about plugins: a change they can notice
  always raises the version of the API.
- **`api` in the manifest** is the range of API versions your plugin works with. fdash refuses a plugin whose range
  contains none of the versions it implements (`PLUGIN_API_VERSIONS`: 0.7.2), at install and at start. The range
  starts at the API version your SDK names: `^0.7.1`, or `^0.7.2` with an SDK made for 0.7.2. The harness and the
  package script refuse another start and a pre-release, which the API never has. A plugin with pages only is protected by its range alone, as it has no server
  code that could report a version.
- **An SDK** only helps to develop against one version of the API, which it names (`PLUGIN_API_VERSION` in
  `@fdash-app/plugin-sdk/server` and in the crate `fdash-plugin-sdk`). Its own version counts its own changes and
  may differ. The plugin reports the API version of its SDK when it starts, and fdash runs it when it has that
  version or a newer one of the same line (same major; for `0.x`, same minor).
- **A WebAssembly component** carries the API version it was built for in the names of its imports and exports. fdash
  reads them at install and refuses a component of another line or of a newer version, whatever the range says.
  Within a line it keeps running without a new build. Build it again for each new line: fdash runs components of its
  newest line only.

- **Capabilities** are for what an fdash may lack or switch off although its API has it: list one in `uses`
  and check before using; a plugin that `requires` it is not started where it is missing, with a
  clear reason, instead of failing on a call.
- **The manifest format** is `manifestVersion` 1; unknown fields need the `x-` prefix.
- `@fdash-app/plugin-sdk` brings the `@fdash-app/contracts` it was made with as its dependency; import only the SDK.

### When the version of the API rises

| Change                                                                             | Before 1.0 | From 1.0 |
| ---------------------------------------------------------------------------------- | ---------- | -------- |
| Breaking: something is removed, renamed, needs more, or fdash sends a new value    | minor      | major    |
| Addition: a new function, interface, message, capability, optional field or option | patch      | minor    |
| Fix that a plugin can notice                                                       | patch      | patch    |
| Anything a plugin cannot notice, a new version of fdash or of an SDK               | none       | none     |

An addition raises only the patch before 1.0, because a new minor version is another line: every plugin with
`^0.7.0` would be refused and every component would have to be built again for something it does not use. A plugin
that needs the addition says so in its range (`^0.7.2`), and an fdash without it refuses the plugin at install.
fdash may send a page a message of a new type at any time; that is an addition. The page part of the SDK drops what it does not
know. A page without the SDK must do the same: look at `type` and ignore every message it has no use for.
For the types of the WIT it counts who sends them. What only your plugin sends (`plan`, `operation`, `task-result`) may
get optional fields and new cases, and what only fdash sends (`task-request`, `http-response`) may get optional fields. Your
component does not know them and runs on. What goes both ways gains no value or case within a line. The list
`error-code` does not change at all: a component built with another list does not load.

## Not available yet

Declared in the manifest and validated, but not used by this fdash: named
reports. Plugins may declare them now; their manifests keep loading when fdash adds them.
