# Plugin commands and tasks (M5, layer 3)

Part of the [architecture overview](../architecture.md).

- **Commands.** `InvokePluginCommand` (application) checks access to the plugin and read access to
  the selection, that the plugin is enabled and declares the command, and calls `commands.invoke`
  in the plugin host. The action decides the answer: a message, a started task (a `pluginTask` job
  with the plugin's version), a plan (checked like a core plan and stored as a pending plan the user
  must confirm), a folder to open, or a form (capability `forms`). The form waits in
  the application's `PendingForms` (in memory, 30 minutes, at most 20 per user) with the plugin's
  `submit-command` and `context`, which never reach the browser; `SubmitPluginForm` checks the
  answer with the domain's `plugin_form.rs` and runs that command where the form was opened,
  with `formValues` and `formContext`. The web app shows it in `PluginFormDialog` (ui-kit `Modal`
  and `FormFields`). Routes `POST /plugins/:id/commands/:commandId`,
  `POST`/`DELETE /plugins/:id/forms/:formId`.
- **A new entry's name.** A text field of a command's form may have `format: "entryName"` (`CommandFormSchemaSchema`;
  settings have no such field). The adapters keep it as `TextField::entry_name`; `plugins/entry_names.rs` checks
  such values in the folder the command was run in (the name, the root's name rules, nothing there yet) before the
  form is answered. A client gets the schema without `format` and, beside it, `newEntries` (the folder and the
  fields); the web app lists that folder and says what is wrong while the user types, with web-core `checkNewName`,
  which the inline rename uses too.
- **Where the cursor goes.** A plan may name `shows`, an entry; New folder names its folder. It is stored with the
  plan, and the web app (web-core `jobs/shown-entry.ts`, `use-show-after-job.ts`) puts the cursor of the panel that
  started the job there once it succeeded, unless the user has moved the cursor or left the folder meanwhile.
- **Plugin columns.** `ComputePluginColumn` (capability `columns`) checks access, that
  the plugin is enabled and declares the column, stats the paths (at most 200) and calls
  `columns.compute` in the plugin host once for the entries it has no value for; values are kept
  in a 10,000-entry cache keyed by plugin, version, column, path, size and modification time.
  Route `POST /plugins/:id/columns/:columnId`. In the web app `usePluginColumnCells` asks per
  column for 50-row blocks of the rows the `FileList` reports on screen (`onVisibleRange`) through
  React Query and fills the rows' `extra` cells; the listing never waits for them, and the
  two-line rows show no plugin columns.
- **Host imports.** The host and the sandbox serve `log`, `kv` (scopes `global` and the caller's
  `user`) and `settings` (`get`; `set` only for an open screen); `files` (read-only), `job.progress` and `job.ask` only in a task.
  The text of a file comes from `files.readText`, decoded by `TextDecoder` of `fdash-encodings` on its way (a test compares it with the text viewer's), in the encoding the plugin names or the one that is found out, so no SDK has a decoder.
  Bytes of a file come from one function, `files.readFile`: of a path there, and of a file that fdash gave by number (a mount's
  archive, a rendition's source) also in the host.
  `kv` and `settings` always reach the server's `PluginStore` (SQLite `plugin_kv`,
  `<config>/plugin-data/<id>/settings.json`, format 3 with a revision and sets, ADR-0053); the worker forwards them
  (`storeRequest`). The owner edits the settings through `GetPluginSettings` and
  `UpdatePluginSettings` (`GET`/`PATCH /plugins/:id/settings`, API 5.1.0): the manifest's form
  schema is checked by the domain (`plugin_form.rs`), a change is partial and based on a revision
  (ADR-0019), and `secret` fields are answered only as set or not. `?set=phone` changes what differs on a
  phone, never a secret; `settings.get` answers the values of the device the user called from, with the
  manifest's defaults for the others and without what the schema does not take (`plugins/settings.rs` in
  `fdash-application`, which the use cases share); `settings.set` checks and saves as the page of the settings does, but never a
  secret nor a value that holds already, and on a revision that changed meanwhile it starts again. The device is known
  (`PluginCaller`, from `x-fdash-device`): remembered with the call in `PluginProcess`, stored with the task of a job
  (`JobTask.device`), part of the key of cached column values. Renditions and mounts use Everywhere. `ListPluginSettings` answers all at once and leaves out what cannot be read. The web app draws the form with
  the ui-kit `FormFields` from web-core's `formFields`/`formAnswer`. Every host
  capability is one the core offers; a context that cannot serve an import answers
  `unsupported`.
- **Tasks** (ADR-0024). The `JobCoordinator` asks `PluginTasks` before starting a task: the plugin's
  location, the readable roots (manifest `fs: "read"` and `AccessPolicy`) and the caller; a changed
  plugin version is recorded on the job (OQ-5). The worker starts the plugin process with context
  `task` as a sandbox in its own process group (Node permission model: read access to the
  application and the plugin folder only), calls `tasks.run`, serves files over binary streams,
  throttles progress and turns `job.ask` into a `choice` question. `$/cancel` tells the plugin a
  job was cancelled; the supervisor's escalation kills worker and sandbox together. The result
  goes back to the server, which stores a plan for the preview, or starts it (next point), and the report (`job_reports`,
  `GET /jobs/:id/report`). Disabling a
  plugin cancels its active jobs.
- **Plans without the preview** (ADR-0061 decision 4). `take_plan` (`plugins/direct_plans.rs`) checks the plan of a command, a form or a task and makes it a job or keeps it for its preview; it is the one
  place that decides, also for what fdash plans for a plugin. A plan runs without the preview when it says
  `direct`, the plugin may (`PluginView::may_change_directly`: enabled, `permissions.changes` of its manifest, not taken back) and the plan is one that may
  (`Plan::may_skip_preview`, not `requires_confirmation`, which is what clients hear: no delete, nothing replaced unasked, no file of several hard links). Else it is previewed and nobody is told. The checks are those of every
  plan; the core submits it itself and it is never in the plan store, so no client can look at it or change it, and one that submits its id gets the job that is there. A command answers with the job; a task's result names it
  (`startedPlanId`), and its id comes from the task's (`<task>-plan`), so a task that runs again after a stop starts it once.
- **A plugin that does not run** (refused for its plugin API, disabled, removed) loses no job that waits for it.
  `plugins/not_running.rs` tells which plugins a task, a draft or a plan needs (its operations, and the providers of the
  archives its paths lie in) and why the first of them does not run: `PLUGIN_ERROR` with `details` `pluginId`, `status`,
  `reason: "notRunning"` and `why`. Resume, Start of a draft, a retry and a new plan are refused with it before anything
  changes. A queued job whose turn comes becomes `interrupted` with it as `error`, not `failed`. `tell_why_jobs_wait` sets it on interrupted
  jobs and drafts or takes it away: at each start, when a plugin is enabled or stops, and with the maintenance. A draft with it
  does not expire. When the plugin is back, the time of a template begins again; a clipboard keeps its own, as a paste takes the
  newest one, and may expire then. `why` is stored with the job, so for a plugin that failed
  too often it leaves out the plugin's own words. An undo
  needs the core only and works.
- **HTTP in tasks** (brief 8.8). A task's `http.fetch` is made by the worker, never by the sandbox
  (which has no network): `PluginTasks` passes the manifest's `permissions.network` in the
  `pluginTask` start (`network`, worker protocol 7 and later), `fdash-job-runtime` `task_http.rs` checks the URL
  (`http:` or `https:`, no credentials, a listed host on the scheme's default port
  or on its listed port, `*.domain` for subdomains) and calls the `HttpClient` port
  (`UreqHttpClient` in `fdash-adapters`; no redirects followed, 30 s default
  and 120 s maximum timeout, aborted with the job). The body goes to the plugin on a binary
  stream. A request body is text only; the plugin host context answers `unsupported`.
- **Web.** The enabled plugins' commands are registered as `plugin.<command id>` (their own titles
  and icons, `fromPlugin`) and listed in the file menu and in More (`MenuState.pluginCommandIds`)
  while their `when` clause holds; `usePlugins` runs them and shows the plan preview (Run or
  Cancel; `usePlanPreview` keeps it open until the core took the plan, with the reason when it refuses; a lost answer closes it, as the job may exist; its
  operations are a ui-kit `LongList` whose rows and filters are web-core `planRows` and `planFilters`: an edited file takes
  one line, a folder says once what most of its files have in common, and counts lead to what needs a look) and a task's report (`job.showReport`, a `DataTable` with Copy).
- **When clauses** (ADR-0025). The language (parser with positioned errors, total evaluator, the
  key names `WHEN_CONTEXT_KEYS`) is in `contracts/src/when/`, used by the discovery (a clause that
  does not parse fails the plugin; unknown keys are logged once per plugin) and by web-core, which
  computes the values in `commands/when-context.ts` (`whenContext`, `whenLookup`: targets by
  "marked, else cursor", extensions, writability, mounts, the tab's view state, layout, input,
  host and platform capabilities). A plugin command whose clause is false is disabled; menus hide
  disabled plugin commands, the registry ignores their keys. The keys come from web-core `pluginKeymap`: defaults of the one keymap,
  without those that a default of fdash or of a plugin before has.
- **Command looks** (ADR-0025, ADR-0026). `commandLook` (web-core `commands/command-look.ts`) gives
  a command's title and icon now: the first of its `variants` whose clause holds, else its own;
  `MenuState.lookOf` and apps/web `commandView` feed menus, More, the action bar, the header and
  the function-key bar from it. A plugin command's `iconSvg` (sanitised at discovery by
  `fdash-adapters` `plugins/svg_icon.rs`, carried by `GET /plugins`) and its plugin badge are
  drawn by ui-kit `Glyph` (a CSS mask from a `data:` URL, never inline markup).
- **Command categories** (owner decision 2026-12-21; ADR-0061 decision 5). A command may name a shared
  `category`, a plugin's in its manifest and fdash's own in web-core (`folder.create` names `new`), and a
  plugin may declare categories (`contributes.categories`, `{ id, title, icon? }`); all optional. A command
  may have a `shortTitle` for inside the submenu of its category (`shortLook`); a title that a variant
  gives is shown as it is. One rule resolves the categories, `resolveCommandCategories` in
  `contracts/src/plugins/command-categories.ts` (well-known ids `WELL_KNOWN_COMMAND_CATEGORIES` win, then
  the first declaration by plugin id, else a title made from the id): the discovery logs its warnings
  (clashes, undeclared ids) and `GET /plugins` carries `category`, `shortTitle` and `categories` (icons
  sanitised like command icons). The web side is the feature module `command-categories`
  ([Features are modules](modules.md)): web-core `modules/command-categories/` holds `well-known.ts` (titles
  and icons of the well-known ids) and `command-category.ts` (`pluginCategories`; `categoryGroups`, the
  module's `commandGroups`), apps/web `modules/command-categories/` the well-known titles. The core offers
  generic command groups: `CommandGroup { id, look }`, a module contribution `commandGroups` (the group of
  a category), `inCategories` (puts `Command.group` on every command that names a category, fdash's in
  `CORE_COMMANDS` and the plugins' in `pluginCommands`; the first module's group wins), `groupEntries`
  (`commands/group-entries.ts`) and `groupedTitle` ("Group › Title" on the shortcuts page, the title alone
  for a command with a short title). In a menu a group with two or more listed commands is a
  `MenuSubmenuEntry` with `children`, one with a single command shows it as itself. A group that a command
  of the core's part names stands at that command's place, with the plugins' commands of it; any other
  stands among the plugins' entries after `separatorBefore`, sorted by title. On the phone's action bar a
  category stands at the place of fdash's command of it once it has two or more (`barCategories`,
  `commands/bar-categories.ts`): the button has the category's title and opens its list (the menu
  `group:<id>`). A plugin command the user put on the bar stays at its own place and is not among them, as
  in More. Stored action bar lists hold command ids only, so they stay as they are. Without the module no
  command has a group: menus list plugin commands flat, sorted by title, and fdash's as ever.
  ui-kit `Menu` draws a `MenuItem` with
  `children` as a submenu: a Radix popover flyout beside the item on fine input
  (`menu-submenu.tsx`: hover, Right Arrow or Enter opens it, Left Arrow or Escape closes it), a
  drill-down in the sheet on coarse input (`menu-drill.tsx`: a "‹ <submenu>" back row, a Back
  entry that returns to the parent level first). The choice is made in `Menu` only.
- **Built-in plugins.** `plugins/<id>/` with `manifest.json` and a Vite bundle `dist/server.js`
  (the SDK bundled in); Checksum hashes the selection with a pure JavaScript SHA-256 while the bytes
  stream.
