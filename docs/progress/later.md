# Later: ideas and known gaps

Nothing here is decided or begun, unless a line says so. **Each needs the owner's yes.** Take a line out when it is done, or when the owner drops it. Written on 2026-12-28; what was measured or only read in the code
is said. Questions with options stand in [open-questions.md](open-questions.md), the steps in work in [viewers-as-plugins-plan.md](viewers-as-plugins-plan.md).

## Listings

- **Live updates.** Folders are not watched (OQ-17), also not those reached through a link: a change made outside fdash shows when the folder is read again (after a job, on reconnect, when the window gets focus). It would
  need a watcher in the core for the folders that tabs show (following links to the real folder, with a fallback for shares that tell of nothing) and an event of the API.
- **A share that does not answer, behind a link,** holds file threads of the root the link is in, not threads of its own. Sixteen calls that hang there would stall that whole root until the system gives up (2027-01-01).
- **Disks that come and go, told by the system** instead of the look every 2 seconds (ADR-0066; proposed to the owner on 2027-01-01 for after 0.17.0). Linux: wait on `/proc/self/mountinfo`, which wakes the reader at each
  change. Windows: `CM_Register_Notification`, which needs no window; a card changed in its reader and the letter of a network drive are told otherwise or not at all, and are read when the window gets focus, as today. No look at intervals stays (owner, 2027-01-01). It is work in the core, which the native app keeps.

## Described screens

- **The icon of a button in a row of a table** has no effect; the button shows its label.
- **A whole strip coloured by its tone,** for a bar with a warning. It needs four new backgrounds in both themes. The owner chose the sign with coloured text on 2026-12-29.
- **More than 24 columns in a table,** for example for a table read from a file. It needs a table that scrolls sideways: today a column without room goes to the second line of its row, and with 100 columns that line cannot be read
  and a page of scrolling is six times slower (measured on 2026-12-29, [semantic-types-plan.md](semantic-types-plan.md), section 5).

## Text viewer

- **One row for one line of the file.** A line over 2 KiB is cut into pieces that show as rows of their own, also without word wrap ([text-viewer.md](../architecture/text-viewer.md)). The
  length is a setting, from 2 to 16 KiB. Notes for doing without the cut, from reading the code, nothing tried:
  - The pieces of a line can be inline parts of one row. The browser then joins them without wrap, and with wrap the seams inside a block vanish.
  - For that a block must not cut a line of up to 64 KiB, and going into the middle of such a line has to load it from its beginning.
  - In a file that is loaded whole (up to 2 MiB and 20,000 lines) the blocks of a longer line can stand side by side, so any line there is one row.
  - In a larger file a line over 64 KiB cannot be one row without a second way of loading, sideways. It could be shown wrapped, with a note. With wrap a block can begin where the last row before it ended, so no short row shows.
  - If this works without freezes, the setting is probably not needed. The risk is a view with many lines of 50 KB, which has to load and lay out a few MB at once.
- **The first text after opening the page takes longer with the viewer as a plugin:** in the middle 64 ms instead of 44 on a computer, 251 instead of 178 with a phone's profile in Chromium; later ones are as fast as before
  ([text-viewer-plugin.md](text-viewer-plugin.md), section 8). It is the code of described screens and React that runs for the first time, not a wait for the plugin. No small and safe remedy was found. Drawing a hidden screen ahead
  would be one; it was not tried.
- **An empty file answers 416** when a range of it is asked for. The text opens properly, but the browser logs an error. It is the core's rule (`http_range.rs`), held by a case in `files.conformance.ts`. To decide: an empty 200 there, which changes that case on purpose.
- **Regular expressions** in Find, whole words, marks of matches on the scrollbar, colours for languages: left out of the first version ([large-text-viewer-plan.md](large-text-viewer-plan.md), section 9). The crate `regex` made the executable
  1.1 MB larger (ADR-0051).

## Phone and connection

- **A dead connection that looks alive** after a phone slept. The app connects again at once when the network is back or the page is shown, but leaves a connection alone that seems to stand (decisions log, 2026-12-28).
- **Hiding bars on a phone** while one reads, for more room. Only an idea.
- **A share whose upload fails is lost.** `upload` in `use-uploads.ts` answers `true` however the upload ended, also when it only asks about names that exist, and `handleShare` (`handle-share.ts`) then discards the shared files. Who closes that question, or
  had no connection, has to share again.
- **A reload while a share asks for its folder** does not ask again; only the next reload does. The page then stands on the entry of the picker, which has no share in its address, and goes back to the one that has it (`dropLeftOver` in `timeline.ts`) after
  the share was looked for, which happens once (`share-target-runtime.ts`).
- **Dragging the handle of a selection on a phone** (`selection-region.ts` of ui-kit): when the other end is so far out of sight that it is not painted (about 200 lines), the marking may look wrong meanwhile. It is put right about a second after the
  finger rests; the handles are then gone until a tap on the marked text. A finger held still beyond the edge does not scroll on.
- **Resumable uploads** ([ADR-0029](../adr/0029-upload-jobs.md)): an upload that broke off starts from the beginning.
- **The crumbs of the path as places to drop files on** (decisions log, 2026-12-21).

## Plugins

- **Editors:** what comes after the steps of [editors-plan.md](editors-plan.md) stands there under "Later".
- **A page in a frame fills its header too** (PDF, SVG, pages of other plugins). Proposed, not decided: it hands over the same description of a header as a screen. Until then fdash writes the name above it. What it takes stands in
  [viewers-as-plugins-plan.md](viewers-as-plugins-plan.md), "What has to be settled in a step".
- **Encodings in the SDK,** found by the plugin outside this repository: there is no way to decode bytes, `openText` does not say that its encoding was guessed (only a view does), and the test harness lacks other encodings.
- **The press tip of an icon button in a line** is clipped with a finger.
- **Server functions for pages in a frame.** A page can start a task and use the store of its plugin (ADR-0045, ADR-0046), but has no short call into its plugin's server code, as a screen has with its handlers.
- **What the text viewer had to work around in the SDK** ([text-viewer-plugin.md](text-viewer-plugin.md), section 2):
  - fdash does not write a size or a count for a plugin ("3.9 MiB", "150,000") by the language and the settings.
  - A checkbox has no longer accessible name beside its label.
  - A number field has no `on_submit` and does not read "120 000", so "Go to line" is a text field and a phone shows its keyboard for letters.
- **A border that a plugin remembers** may be forgotten when it is moved right before a reload: the new place goes to the plugin first, and only its answer is stored (`remembered-values.ts`). The core could store it itself.
- **Undo, redo and done** in screens have fixed keys (Ctrl+Z, Ctrl+Y or Ctrl+Shift+Z, Ctrl+Enter). They are not in the settings, so a user cannot change them.
- **Several errors at one step of a viewer** that the user had not seen show only the last one above the next file.
- **Eight reads that hang stop all further reads of that screen,** as on a network share that does not answer: a new one waits 10 seconds and fails (`READS_AT_ONCE` in `screen_files.rs`). The review of the reading of files found that this holds
  also when the plugin has cancelled those reads; nobody has worked on it.
- **A screen whose files all hang** leaves threads to the user, but several screens on one root are not bounded together (decisions log, 2026-12-28).
- **Memory of open screens:** first share rows that are only read, then close sessions that were silent for long, if it ever runs short (decisions log, 2026-12-28).
- **Other plugin repositories** than ours, and `http:` for them ([ADR-0047](../adr/0047-plugin-repositories.md)).
- **Choosing a file type when plugins disagree** (OQ-11), until a second plugin declares file types.
- **Components of fdash in pages of plugins,** and one viewer page loaded ahead: ADR-0059, on `docs/page-toolbars` and `feat/viewer-made-ahead`. ADR-0060 says what of it still counts: PDF, SVG and pages of other plugins.
- **A converter for files, and long texts made by a task and kept in the cache** (viewers' plan, "Order").

## Files and jobs

- **Faster writing of tags.** An edit always writes the whole new file beside the old one. Steps 2 and 3 of [ADR-0049](../adr/0049-editing-files-in-place.md) write in place with a journal, or clone the file. Measured on NTFS: 4 KiB in a
  file of 600 MB take 6 ms with a journal and 389 ms with a copy. It is the first code that destroys old bytes, so it needs all the tests named there.
- **Undo** of copies, of edits of files, and a call for plugins ([undo-jobs-plan.md](undo-jobs-plan.md), steps 6 and 7; ADR-0049, step 4). A trash for deleted files is another feature.
- **A finished undo does not say again what stayed as "uncertain".** Only its preview does.
- **Every finished job loads all open folders again** (`use-jobs.ts`), whatever it touched. A list of the folders of a job would narrow it and serve a view of what a job did.
- **Overwrites that Windows refuses at random:** OQ-18.
- **A file system whose clock is more than 2 s behind the server's,** and a renamed file on FAT under Windows: the open cases in [file-jobs.md](../architecture/file-jobs.md) ("Still open").

## The code and the release

- **The release builds the image twice:** the tag builds and checks it, publishing builds and checks it again. Publishing the checked one would save about 10 minutes and be surer. Proposed, not decided.
- **Packages are built on every push to `dev`,** also when only texts changed: about 4 minutes beside the tests. Taking the last ones would need another way to name the commit in them (seen on 2026-12-31).
- **`e2e/electron/desktop-drives.spec.ts` fails now and then:** the message is "The item does not exist (any more)" instead of "This drive or folder is not connected." (seen in CI on 2026-12-31). The cause is not known.
- **On a phone the settings page "Locations" cuts off** a long path with the original name behind it, and the overview has no "Hide" there; the page does it.
- **Icons of the system in the lists** (an idea of the owner of 2027-01-01): those of Windows for files by extension, for programs and shortcuts, and for folders with an icon of their own; a setting. Best **with the native app**: only the code that asks Windows for an icon would stay from a version in Electron.
  Places on a network or in a cloud keep the general icon, as asking may reach for the file.
- **A paste in Explorer of files from an archive that fdash refuses** shows nothing in fdash.
- **The caches of CI are over the 10 GB** that GitHub keeps (11.2 GB on 2026-12-31), so old ones go.
- **The core divided by domain,** steps 3 to 8 of [core-modules-plan.md](core-modules-plan.md): about 900 moved files, no new function. The trial with two modules is done; the owner decides about the rest.
- **What 1.0 needs:** saved data of each release, migrations, a backup before them ([ADR-0048](../adr/0048-the-apis-are-guarded-by-fingerprints-and-cases.md) "Before 1.0").
- **Publishing the SDKs:** the Rust crate reads the interface from outside its folder ([releasing.md](../releasing.md) "SDKs").
- **wasmtime 60,** the next release with long support, due in August 2027 (decisions log, 2026-12-24).
- **Several users:** access checks for plans with many sources have to be done together then (G28 of the first review).
- **Moving tabs between windows by dragging** and moving a running page without loading it: step 11 of [viewer-tabs-plan.md](viewer-tabs-plan.md).
- **fdash's own user interface in our components** has a plan now: [own-screens-plan.md](own-screens-plan.md).
- **The desktop app:** signing, the other Electron fuses (M6-28), a hint of the deployment for plugins (OQ-13).
- **Accessibility:** the lines marked "Later" in [m6-accessibility.md](m6-accessibility.md), and the checks with real screen readers.
