# Viewers as plugins: plan

Plan of 2026-12-27 for [ADR-0060](../adr/0060-viewers-are-plugins-composed-of-elements.md) (Accepted). The owner released steps 0 to 9 on 2026-12-27; steps 10 to 13 were to be asked again. Steps 10, 11, 12, and 14 without the image viewer are built since 2026-12-28; 13 waits for the owner's yes, and with it the image viewer's row of 14. Steps 3a, 9a and 14 were added the same day. A spike on a
local branch shows the notation.

## State on 2026-12-28

| Step       | State     | Where                                                                                               |
| ---------- | --------- | --------------------------------------------------------------------------------------------------- |
| 0 to 6, 3a | done      | `dev`                                                                                               |
| 7          | done      | `dev`, batch 16: `ui.textView`, `ui.textPlace`, `text_view`; its encodings came with step 11        |
| 8, 8a, 9   | done      | `dev`; screens in Rust as viewers in batch 14                                                       |
| 9a         | not known | in the repository of that plugin; ask the owner. fdash 0.14.0 loads only plugins for plugin API 0.7 |
| 10         | done      | `dev`: [text-viewer-plugin.md](text-viewer-plugin.md)                                               |
| 11         | done      | `dev`: `rust/crates/encodings`, and the setting for the length of a line                            |
| 12         | done      | `dev`: plugin API 0.7.0                                                                             |
| 13         | not begun | the trial of its gate is done                                                                       |
| 14         | done      | `dev`, all but the image viewer, which waits for 13: "The last step"                                |

What is unreleased is in "Unreleased" of the changelogs.

## Rules

- Each step is merged alone and leaves `dev` working. Today's text viewer stays until step 10 and is compared with the new one.
- New parts of an API are additions with a fingerprint and a behaviour case (ADR-0048). The numbers of the versions are given when a step is merged.
- **Gate** marks a step that does not start or is not merged before its figures are there.

## Units

Settled by the owner on 2026-12-27: with a mouse a unit is 22 px, with a finger 30; a line is 1, a bar 1.5, halves are allowed, the least is 1. The definition is in
[ADR-0060](../adr/0060-viewers-are-plugins-composed-of-elements.md) decision 2 and, for fdash's own frame, in [styling.md](../architecture/styling.md).
`--fd-unit` is `max(least, 1.5 x text + 1 px, rounded up to even)`; `UNIT_PX` in `density.ts` has its numbers.

Measured in the running app (headless Chromium, 1920 x 1080 with a mouse, 412 x 915 as a phone, compact density), before and after step 0:

| Part                       | Units | Mouse         | Finger      |
| -------------------------- | ----- | ------------- | ----------- |
| Header with tabs           | 1.5   | 30.4 to 33 px | 44 to 45 px |
| Path row                   | 1     | 25 to 22 px   | 36 to 30 px |
| Column header              | 1     | 24.1 to 22 px |             |
| Bar over a text or a page  | 1.5   | 32 to 33 px   | 44 to 45 px |
| Status line                | 1     | 27.6 to 22 px | 25 to 30 px |
| Function keys with a mouse | 1     | 26.9 to 22 px |             |
| Actions on a phone         | 1.5   |               | 48 to 45 px |

First numbers for the parts of a screen, to be tried in step 2:

| Part                                 | Units     | Mouse  | Finger |
| ------------------------------------ | --------- | ------ | ------ |
| Strip of thumbnails                  | 5 across  | 110 px | 150 px |
| Field, least                         | 8 across  | 176 px | 240 px |
| List at the side                     | 10 across | 220 px | 300 px |
| Text or a side of a split, least     | 12 across | 264 px | 360 px |
| Details                              | 14 across | 308 px | 420 px |
| Table that takes what is left, least | 9 high    | 198 px | 270 px |

A phone 412 px wide has 13 units, so two texts stand under each other there and a strip beside a picture gives way; a tablet 744 px wide has 24 and shows two.

A line holds small texts, small buttons and progress. A field needs a bar. With a finger a button of a line is hit over 30 px, so what is pressed often belongs in a bar.

## Reading

Settled by the owner on 2026-12-27: one way for all plugin code on the server, archives included. Pages in a frame keep addresses.

| Where           | Today                                                              | Then                                                      |
| --------------- | ------------------------------------------------------------------ | --------------------------------------------------------- |
| Task            | `files.read(path, offset, length)`, by hand or with `fileReader`   | `open` of what `stat` or a listing told, `read`, `stream` |
| Operation       | the same, only its inputs                                          | the same as in a task                                     |
| Archive         | `source.read(mount, offset, length)`, name and size in the request | an opened file comes with each call                       |
| Rendition       | the same call; in TypeScript already an object with `read`         | an opened file comes in the request                       |
| Edit of a file  | `HostFile` in Rust, `fileReader` in TypeScript                     | an opened file; bytes in memory can still stand for it    |
| Screen          | nothing                                                            | `openFile(path)`, with a listener for changes             |
| Page in a frame | `file.url`, `text.url`, `rendition.url`                            | no change                                                 |

- **Only renamed:** `source-name` and `source-size` become the opened file; `fileReader` and `HostFile` become `OpenFile`; `files::read` for a whole file becomes `stream`.
- **Really changes:** in the WIT `files.read` takes which file it is, a path or the number of a given file; the interface `source` goes. In both SDKs the opened
  file is one type. Listing and `stat` stay by path. What an archive hands out itself (`vfs.read`) stays: there the plugin is the one that is read.
- **As fast as today:** the bytes still flow through `bytes.read` in pieces of at most 1 MiB, read ahead by the link, and opening sends no message.
- **Removed:** `source`, `fileReader`, `HostFile`, the two adapters of `archive-zip`, the one of `renditions`.
- **Who follows:** `checksum`, `archive-zip`, `renditions`, the template, the test plugins and fakes. Of the plugin outside this repository one file reads bytes
  (`t.files.read` with an offset), as far as its branch shows; others only list.
- **Where one shape costs more than it gives:** `Text` in archives and renditions. The type fits, but the core would have to serve searches there and nobody
  needs it. It works in screens and tasks; elsewhere it is added when a plugin asks for it.

## Steps

| #   | Step                                                                                                                                                                                                                                                                                                                                               | The user notices                                                                             | Tests                                                                                 |
| --- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------- |
| 0   | **fdash's frame in units:** lines of 1 and bars of 1.5, one token, the size of plugins' pages follows (`fdash-page.css`)                                                                                                                                                                                                                           | bars and lines have even heights                                                             | density tokens, touch targets, end to end                                             |
| 1   | **Settings for plugin code.** The core fills in defaults; `settings.set` and news of a change for a screen's server code (WIT, plugin API)                                                                                                                                                                                                         | nothing                                                                                      | use case, conformance, both hosts                                                     |
| 2   | **Arrangement.** `row`, `column`, `line`, `bar`, `panel`, `details`, `spacer`, `splitter`, units and the one function for little room, beside today's elements. A bar's menu "..." for what does not fit. An arrangement of its own for little room. A checkbox in a bar is drawn as a button that stays pressed. Web app, preview, TypeScript SDK | nothing                                                                                      | web-core, shared cases, preview in both themes, phone                                 |
| 3   | **Shortcuts of screens and viewers** in the manifest, shown and changed in the settings, shown at their buttons                                                                                                                                                                                                                                    | more entries in the shortcuts once a plugin has them                                         | keymap, conflicts, typing in a field                                                  |
| 3a  | **Shortcuts of pages in a frame**, from the same part of the manifest: `page.onShortcut(name, run)`. fdash tells the page the keys now set, the SDK matches them with the one rule for letters (`chordCode`). The PDF viewer moves to it, and its own copy of that rule (`keys.ts`) goes                                                           | the PDF viewer's shortcuts stand in the settings and can be changed                          | behaviour case of the page call, PDF e2e with QWERTZ and changed keys                 |
| 4   | **One way to read** in tasks, operations, archives and renditions: WIT, both hosts, both SDKs, the built-in plugins, the template. **Gate:** no slower than before, see below                                                                                                                                                                      | nothing                                                                                      | today's cases of these plugins unchanged, conformance                                 |
| 5   | **Opened files in screens.** Open, bytes, listener, close; for the plugin and for elements. Permission and access policy at each use                                                                                                                                                                                                               | nothing                                                                                      | use cases, conformance with a file that grows, vanishes, sleeps                       |
| 6   | **`text-model` divided** into reader, view and today's viewer on top of both. The search becomes a state of the view instead of the Find panel, and the view can go to the n-th match                                                                                                                                                              | nothing                                                                                      | its cases stay as they are, own cases for the search                                  |
| 7   | **Text and its view as elements** over opened files, and a text of the plugin's own. `Text` in tasks. The text has the focus when a screen opens, unless a field asks for it                                                                                                                                                                       | nothing                                                                                      | shared cases, `desktop-text-markup.spec.ts` for the element, keys right after opening |
| 8   | **A screen as the viewer of a file.** The manifest names a `screen`; F3, Open with, the name of the tab and the remembered place work as for a page. What is shown while the plugin or the connection is away                                                                                                                                      | nothing                                                                                      | e2e with a test plugin, a killed plugin, a cut connection                             |
| 8a  | **State, `bind` and what is remembered** (ADR-0060, 9 to 11): the store in the core for each user, computers and phones apart, with a reset and with the removal of a plugin; the TypeScript SDK gets `state`, `bind` and `remembered`, `focus` by name and the names it shares with Rust. Rust gets the same in step 9                            | what was set by hand in a screen is there again, and can be reset                            | use cases, conformance, shared cases for both SDKs, e2e with a reload and a phone     |
| 9   | **Rust SDK for screens** with notation A, handles, test harness and template. The messages of the compiler for usual mistakes are kept as a test                                                                                                                                                                                                   | nothing                                                                                      | the 21 mistakes of the spike that concern A                                           |
| 9a  | **The plugin outside this repository** moves to the new arrangement, the one way to read, and saving of settings from its code. Its release needs the owner's yes                                                                                                                                                                                  | its screens arranged anew, also on a phone                                                   | its own tests, against a core with steps 1 to 9                                       |
| 10  | **The text viewer as a plugin in Rust.** Needs the owner's yes to the look. Then the app's own viewer goes                                                                                                                                                                                                                                         | buttons answer after a round trip, and not without a connection; order of the bar on a phone | e2e of today's viewer unchanged, startup and opening measured                         |
| 11  | **Encodings** in the core with the library, and the choice in the viewer. Both tables of Windows-1252 go. No East Asian ones now                                                                                                                                                                                                                   | more encodings are read right, and one can be chosen                                         | texts in each encoding, search and places in them, page and core agree                |
| 12  | **Remove** `split`, `toolbar`, `footer`, the guesses, `source` and reading by path alone, once the plugin outside this repository uses the new parts. Built with plugin API 0.7.0                                                                                                                                                                  | nothing                                                                                      | fingerprint, shared cases                                                             |
| 13  | **The image viewer as a screen**, SVG stays its page. **Gate:** own trial of swiping, pinching and the speed of the next picture                                                                                                                                                                                                                   | should be nothing                                                                            | e2e of today's viewer unchanged                                                       |
| 14  | **Every existing plugin is gone through**, one by one, so that none uses anything old; what is found is fixed. Then the old ways are gone from the plugin API and both SDKs, see "The last step"                                                                                                                                                   | nothing                                                                                      | checks instead of reading where one can hold it                                       |

### What each SDK gets

Everything comes to both SDKs. TypeScript has screens already, so it gets each part with its step; Rust gets reading in step 4 and all of screens at once in step 9.

| Step | TypeScript SDK                                                               | Rust SDK                                                                   |
| ---- | ---------------------------------------------------------------------------- | -------------------------------------------------------------------------- |
| 1    | settings with their defaults, saving them, news of a change                  | settings with their defaults for tasks and operations                      |
| 2    | the parts of the arrangement, `spacer`, `splitter`, `menu`, shares and units | in step 9                                                                  |
| 3    | shortcuts by name, at an element or alone                                    | in step 9                                                                  |
| 3a   | `page.onShortcut` in the entry point `web`                                   | nothing: a page in a frame is written for the browser                      |
| 4    | the opened file in tasks, operations, archives and renditions                | the same                                                                   |
| 5    | the opened file in screens, with the listener                                | in step 9                                                                  |
| 6    | nothing                                                                      | nothing                                                                    |
| 7    | `Text` and `TextView`, a text of the plugin's own; `Text` in tasks           | the same                                                                   |
| 8    | a screen as the viewer of a file, what a tab keeps                           | in step 9                                                                  |
| 8a   | `state`, `bind`, `remembered`, focus by name, shared names                   | in step 9                                                                  |
| 9    | nothing                                                                      | screens with all of steps 1 to 3, 5, 8 and 8a, one return type of handlers |
| 9a   | nothing; what the move shows to be missing is added to both                  | the same                                                                   |
| 10   | nothing                                                                      | nothing; the first built-in plugin that uses it all                        |
| 11   | the encodings and the choice of one for a `Text`                             | the same                                                                   |
| 12   | `split`, `toolbar`, `footer`, `fileReader` and `source` go                   | `source` and `HostFile` go                                                 |
| 13   | the image over an opened file, with zoom, and thumbnails                     | the same                                                                   |
| 14   | whatever old way is still there goes                                         | the same                                                                   |

Shared cases hold both SDKs to the same names and the same behaviour: one case says what the user does and what the screen or the call has to answer, and a plugin in
each language runs it. The names differ only in the way of writing (`atLeast`, `at_least`). A step that adds a part to TypeScript adds its case; step 9 has to
pass all of them, and from then on a part is merged in both SDKs or in neither.

### Order

Step 2 needs 0; 1, 3, 4 and 6 depend on nothing. 5 needs 4; 7 needs 5 and 6; 8 needs 2, 3 and 7; 8a needs 2; 3a needs 3; 9 needs 1, 8 and 8a; 9a needs 1 to 9 and comes before 12; 13 needs 7, 8 and 8a; 11 can come any time after 6.
After step 10 one can stop: PDF and images work as today. Step 14 is then still done, for what was built.

**To measure in step 4,** before and after with `pnpm bench:core` or beside it: a checksum of one large file (the stream), packing one large file and many small ones,
opening an archive with many entries and reading one far in it (ranges), thumbnails of a folder of photos (heads of files). Nothing of this was measured yet.

Later, each on its own: converting a file (a plugin), a view of bytes, long texts made by a task and kept in the cache, an editor; a property that names a field, so
that wrap and numbers need no round trip, only if the delay is felt (ADR-0060 "Alternatives").

## What has to be settled in a step

- **2, settled while building it** (2026-12-28; [described-screens.md](../architecture/described-screens.md) has the rules):
  - In a bar a checkbox, a `select` and a `filter` go into the menu. A field shrinks to its least and stays, a text is cut, a link stays, because only a real link opens as the user wants.
  - Little room is less than 24 units, for everybody. An author names no other number: a second one can be added later without breaking a screen, taking one away cannot.
  - The width is counted from the description and the tab, not measured at each part, so it can be tested without a browser and is the same in the native app.
  - A part of both arrangements is the same when it was made once or has the same `key`.
  - **Movable borders** (wish of the owner, 2026-12-28): `ui.splitter()` between two parts, fixed without it, in both directions and at any depth. Its place holds as long as the tab is open. Where the plugin keeps the
    place, `ui.splitter().bind(state)` (Rust: `.value(x).on_change(handler)`), one percentage.
  - Groups in a bar that go as a whole are left out until a plugin needs one.
- **8a and 9, state** (the rules are in ADR-0060, 9 to 11). To settle when it is built, each with a proposal:
  - **TypeScript** has elements as calls with arguments (`ui.checkbox(label, value, onChange)`), which leave no place for `.bind(state)`. Proposal: every element with a value
    is written as `ui.checkbox("Wrap").bind(state)` or `.value(x).onChange(handler)`, and the calls with arguments go in the same step, so that there are not two ways.
  - **Values that are no longer valid.** A derived `Deserialize` refuses the whole object when one field does not fit, and a field with a type that TypeScript only knows while it
    compiles cannot be checked when it is read. Proposal: each field is read by itself, and one that does not fit keeps the value it begins with.
  - **A splitter** needs a place to begin when it is bound. Proposal: its state is the percentage of its `value`, so the author writes `state(30)`, and the sizes of the parts beside it do not count.
  - **Rust:** a handler runs after `view` has given back `&self`, so `State<T>` has to be a handle that is shared, not the value itself; `get()` answers a copy (`Clone`). Not tried yet.
- **2, plugins' pages:** they get no token for a bar, as that raises the plugin API. Their header is 33 and 45 px high by its padding, but not higher in the
  comfortable density (fdash 51). `--fd-bar-height` goes with the next version of the plugin API.
- **3a:** what is a shortcut and what is a key of the content. The plan: what a user may want to change (search, zoom, next match) has a name in the manifest; arrows, Page Down, Home, End,
  Enter in a field and Escape stay with the page. A page's own shortcut goes before fdash's keys, and the settings say what it covers.
- **4:** whether a range that ends after the file is an error (edits want that) or shorter (archives and renditions expect that). The plan takes shorter, and edits check it.
- **5:** a listener asks for size and time about once a second. It must not wake a disk that sleeps, nor keep one awake.
- **7:** one type, `Text` of `text-model`, holds the reader and its views, hands the answers on itself and says at its end which scans to end; today's viewer is on it. `TextFile` and `FileBytes` are not public for plugins.
- **11, built:** how it works is in `docs/architecture/text-viewer.md` and ADR-0051, 14; fdash draws the choice over every text element where there is a doubt. Left for later, each only when somebody
  needs it: East Asian and Cyrillic encodings; an encoding to begin with in the settings; a choice kept for a file beyond its tab; the choice over a text that is clean UTF-8.
- **7 and 11:** the plugin, the search and the page have to read a file with the same encoding. The core says which; the page decides itself only for a mark or
  valid UTF-8, by the same rule over the same first piece of the file. When a later piece proves it wrong, the core's answer holds for all.
- **5, 7 and 8, opening adds no round trip.** Today a text waits for one answer of the core, its first bytes: the tab opens at the tap by the name of the file, and the
  content probe, the settings and the code run beside the read or were loaded before (`OpenedByName`, "What a text waits for" in `text-viewer.md`). With a viewer that is a plugin
  this has to stay true, tests that count the round trips hold it:
  - Step 5: opening a file is no request of its own before the first read. fdash knows the file it opens a viewer for, so the web app reads its beginning at the tap, and
    the file that the plugin opens in its code is the same one: the element over it takes the bytes that are on their way instead of asking again.
  - Step 7: the text element starts with the first bytes, before its options are known. Encoding and small or large are found out as today, never asked of the plugin first.
  - Step 8: the start of the screen's session runs beside the read and the probe, not after them. Until the probe agrees nothing of the screen is seen, as with a page in a
    frame; when it does not, the session ends and the right viewer comes into the same tab. What the plugin's code did by then must be harmless: a viewer only reads.
  - Settings of the plugin that decide the first paint come with the start of the session or are known in the app already.
- **10:** what the plugin sends first. The text may be asked for before the plugin answered, else a plugin that has to start holds it up.
- **13, the trial of its gate** (2026-12-28, branch `spike/image-element`, not to be merged). The element ran the files of today's `plugins/image-viewer` inside the app, without a frame. In a
  simulated phone the gate holds: swiping, pinching and the next picture are not slower than today. The step itself still waits for the owner.

  | Median [quartiles]                        | Today         | Element       | Element that keeps answers |
  | ----------------------------------------- | ------------- | ------------- | -------------------------- |
  | Swipe, something of the next picture, ms  | 148 [144-171] | 115 [95-120]  | 22 [19-27]                 |
  | Swipe, the next picture sharp, ms         | 163 [159-184] | 130 [123-140] | 42 [36-52]                 |
  | Swipe, the place is empty, ms             | 130 [128-151] | 99 [74-102]   | 0 [0-0]                    |
  | Five quick swipes, the last one sharp, ms | 181 [166-199] | 137 [130-173] | 43 [36-70]                 |
  | Pinch, frames lost, %                     | 11 [8-13]     | 3 [2-7]       | 3 [2-5]                    |
  | Pinch, longest gap between frames, ms     | 47 [44-53]    | 28 [26-32]    | 27 [25-30]                 |
  | Double tap, first change, ms              | 221 [211-227] | 211 [207-243] | 231 [219-239]              |
  - **How it was measured:** profile of a Pixel 7 in headless Chromium, round trip of 60 ms, processor slowed 4 times, 40 JPEGs of 4000 x 3000 whose smaller images were made before, alternating
    rounds on a machine at 90 to 100 % load. 40 swipes, 50 pinches, 8 for quick swipes and the double tap.
  - **Limits:** in two earlier runs under more load today and the element without kept answers were about equal, so that column says "not slower", no more. The element did not yet rename the tab
    or move the cursor, which favours it. Not measured: opening, smaller images made for the first time, GIF, memory, and a pinch while the app is busy (the gestures share its thread).
  - **Kept answers: yes.** The hints of the neighbours are kept with their images, so a swipe asks nothing first. That is most of the gain.
  - **It is laid out on its own.** The first version lost 22 to 24 % of the frames of a pinch, because each move laid out about 640 objects of the app. `contain: strict` alone did not help; its
    boxes also may not be flex items (absolute in a relative one). Then it is 5 objects. A test holds the number of objects per move (`totalObjects` of the trace event `Layout`), not a time.
  - **The neighbours are the app's**, the list behind `viewer.around` (step 8, up to 50 on each side). The plugin names none, and there is no argument for it. The trial says why: with a plugin that
    takes 1.5 s for a message, the fifth of five swipes was sharp after 5 s when the plugin named one neighbour on each side, and after 0.1 to 0.2 s with 20.
  - **The plugin hears which image is shown:** by its file, never "next"; it can be told again, and several are merged into the last. In step 8 it is the other way round: the plugin steps
    (`viewer.show`) and the app follows (`showing`: name of the tab, cursor, saved state forgotten). Here the app steps, so it does those three itself, and `viewer` in both SDKs has to take a shown
    file from outside. There it drops a message `around` about another file than the one it shows.
  - **Rights:** the user's and the plugin's. `GET /fs/content` and the scans of a text check `plugin=<id>` (`feat/text-elements`), but the image comes mostly by `POST /fs/hints` and
    `GET /fs/rendition`, which do not. The hints need the same check. A token of a rendition names the plugin that makes it, not the one that shows it, and is valid for up to 24 hours: it has to
    name both, else it outlives a permission that was taken back.
  - **Proposed element:** `ui.imageView(file)` with `label`, `sharpness`, `onShown(file)` and a state for the zoom. fdash has the gestures, the zoom, the smaller images, the neighbours and an
    error with Retry. When the plugin names another file, the element goes there (not tried). Previous, next, larger, smaller, fit and 1:1 are acts of the element that a button or a shortcut is
    bound to: as plain buttons of the plugin they cost a round trip and rest while it is away. The trial had no such buttons, shortcuts, saved zoom or settings.
  - **Only a real phone can tell:** how it feels under the finger, 90 and 120 Hz, the system's back gesture at the edge, memory with large originals, and Safari, where the layout may behave otherwise.
- **Later: a page in a frame fills its header too** (asked for on 2026-12-28, not begun). The header of a described screen is plain data (`bar`, `menu`, `text`, fields; `screen-elements.ts`) and its drawing asks nothing of the screen but what
  was pressed or changed. A page needs three things: a message of the page API that hands over such a list of elements, messages back for a press and a change, and the same drawing in the frame of the tab
  (`ScreenHeader` of apps/web) with a session that answers to the page instead of the server code. Until then fdash writes the name above a page.
- **13, one placeholder for every picture.** Today a ThumbHash is decoded in two places: for the thumbnails of lists (`placeholder-image.ts` in `apps/web/src/modules/thumbnails`, drawn by
  `row-thumbnail.tsx` of ui-kit) and in `plugins/image-viewer/src/placeholder.ts`. The `image` element of screens (`picture.tsx` of ui-kit) has none, as it takes only pictures from `asset` and `kv`.
  - Step 13 makes one inner component of ui-kit, "the placeholder until the picture is there", and decodes in one place. The thumbnails of lists, `image`, cards, the rows of tables and `ui.imageView`
    use it. The two decoders of today go.
  - The author of a plugin writes nothing about it: no element gets a property for it. fdash takes the placeholder from the hints of the file. A picture from `asset` or `kv` has no such hints and
    stays without one, as does a file whose hints name none.
- **7, 8, 10 and 13, while the plugin is away** (one rule for all screens, no exception for an element): nothing is dimmed or taken away. Only what needs the plugin rests, its buttons, and what the
  app does itself goes on: scrolling a text, zooming, stepping. In the trial pinching and stepping went on with the plugin killed. What the branch of step 8 does otherwise (`screen-view.tsx`, read at
  9fc671441), for texts and pictures alike:
  - The whole drawing fades to 60 % at once, not after a second (`aria-busy:opacity-60`). It has to go.
  - When the plugin ended too often, `EndedScreen` takes the place of the drawing. The drawing has to stay, with the message and its two buttons beside it.
  - The words after a second are a line above the drawing, which moves everything below and gives a fitted picture another size, twice. They have to lie over it or have a place that is always there.
  - `isAway` stops all buttons and shortcuts. Those bound to an act of an element have to go on.
  - Fields take what is typed, as the rule wants. Without a connection only what is loaded can be shown: blocks of the text, the shown and the prepared pictures.
  - How a text scrolls and searches meanwhile is not checked: no element for it is drawn in a screen yet.

## To start 13

**13, in this order:**

1. Ask the owner; the figures of the trial and its limits are in "What has to be settled in a step". Take its results, not its code.
2. **The placeholder component** first, alone: one inner component of ui-kit, one decoder ("one placeholder for every picture" there). The lists' thumbnails move to it, and nothing changes for the user.
3. **Rights:** `POST /fs/hints` and the address of a rendition (`GET /public/files/rendition`) check the plugin that shows the picture.
4. **The element** `ui.imageView(file)` in the contract, web app and both SDKs, laid out on its own, with the answers of the neighbours kept. Its zoom and its steps are acts bound to buttons.
5. **The plugin:** today's keys, zoom and settings as a screen, SVG stays its page. Then the page and the second decoder go.
6. Measure again as in the trial and show the owner the real screen, on a real phone too.

## The last step

**Built 2026-12-28** for every plugin but the image viewer, which waits for step 13. "Good": read, and nothing old was found.

| Plugin                                       | Reading                                     | Arrangement      | Shortcuts                                 | Settings                                   | Viewer                        | Checked                         |
| -------------------------------------------- | ------------------------------------------- | ---------------- | ----------------------------------------- | ------------------------------------------ | ----------------------------- | ------------------------------- |
| `archive-zip`                                | good                                        | none             | keys of its commands                      | none                                       | none                          | yes                             |
| `checksum`                                   | good                                        | none             | none                                      | none                                       | none                          | yes                             |
| `file-types` (runs no code)                  | none                                        | none             | none                                      | none                                       | none                          | yes                             |
| `image-viewer`                               | old: a page with its own preview decoder    | old: its own bar | named; the arrows and Space are its own   | good                                       | old: a page                   | waits for step 13               |
| `pdf-viewer`                                 | page, by address                            | page             | named; Enter, Tab and Escape by the focus | none                                       | stays a page                  | yes                             |
| `renditions`                                 | good                                        | none             | none                                      | none                                       | none                          | yes                             |
| `text-viewer`                                | good                                        | good             | named                                     | good                                       | described screen              | yes                             |
| Template (`templates/plugin`)                | good                                        | page             | none                                      | none                                       | a page, as the example of one | yes; its README named `connect` |
| Sample screens of the TypeScript SDK         | fixed: `facts` decoded bytes                | good             | named                                     | fixed: `covers` had a default of its own   | described screens             | yes                             |
| Samples of the Rust SDK (it has no template) | fixed: `facts` and `file_end` decoded bytes | good             | named                                     | good                                       | described screens             | yes                             |
| Test plugins (Wasm, conformance, end-to-end) | good                                        | good             | good                                      | fixed: `e2e-demo` had a default of its own | good                          | yes                             |
| The plugin outside this repository           | step 9a                                     | step 9a          | step 9a                                   | step 9a                                    | none known                    | in its own repository           |

What holds it afterwards, so that nobody has to read for it again:

- **The API itself is the first check.** What is gone from the WIT, the page calls, the description's schema and both SDKs does not compile and is refused when a plugin is
  loaded. The versions of the plugin API that still had it are dropped with their folders in `packages/contracts/api/`, and the fingerprints show that it is gone.
- **A test over the built-in plugins, the template and those of the conformance suite** (`tooling/architecture/src/every-plugin.test.ts`): its manifest asks for the current version of the plugin API and names no withdrawn capability, and
  a viewer that is a page stands in a list with its reason. The line of the image viewer there ends with step 13, as the test fails once it is no page any more.
- **The elements are all in today's schema**: the sample screens (`tooling/sample-screens/src/samples.test.ts`), those in Rust and the text viewer as components (`sample-screens.component.ts`).
- **A test of the pages' sources:** none compares `event.code` or `event.key` with a letter, as letters are shortcuts with a name (`letter-keys.ts`, in the same test). The image viewer passes it too.
- **The guide** (`docs/plugins.md`) was read once for old ways and mended; its examples that stand for themselves are compiled (`tooling/sample-screens/src/guide-examples.test.ts`).
- Only the plugin outside this repository cannot be checked here: it runs the same tests in its own repository.

## The native app

It is a prototype on branches of its own ([HANDOFF.md](HANDOFF.md#the-native-app)). It draws the same description, so steps 2, 7 and 10 each add cases that it has to pass: rows and columns with GPUI's flexible
boxes, the text over the same reader and view. Its own text viewer goes with step 10. No step waits for it, and it is not released before it passes the cases.
