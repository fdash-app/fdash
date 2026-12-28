# ADR-0060: Viewers are plugins composed of fdash's elements

- **Status:** Accepted (owner, 2026-12-27; steps 0 to 9 of the plan are released, the rest is asked again)
- **Date:** 2026-12-27

## Context

fdash draws texts itself since ADR-0058, but the viewer around them is wired into the web app: `is-text-viewer.ts` names the built-in plugin, and
its toolbar, keys, options and following are code of the app and of `text-model`. The plugin only declares file types and settings. The owner wants a
viewer to be a real plugin with its own logic, preferably in Rust, composed of elements that fdash draws in the web and in the native app.

The elements of described screens (ADR-0050) are arranged by guesses (`arrangement.ts`), so an author cannot say how a screen is divided.
The notation, the layout and the handles below were tried in a spike on a local branch; only its test harness has run them, no user interface has drawn them.

## Decision

1. **A viewer may be a described screen.** A viewer in the manifest names a `screen` or a `page`. fdash knows no viewer by its id.
2. **The author arranges the screen** with `row`, `column`, `line`, `bar`, `panel` and `details`, which nest. The guesses go.
   - A part takes `shares` of the room that is left, or a number of `units`. A text, an image and a table take what is left by themselves.
   - **One unit is a line of the app's text with its room,** never less than the input needs: 22 px with a mouse, 30 px with a finger, 34 px in the
     comfortable density, the same in both directions. It follows the size of text. Units go in halves and 1 is the least. They are a least size: a part grows
     with its content and is never cut, unless it scrolls.
   - **A `line` is a row of 1 unit** (small texts, small buttons, progress) **and a `bar` one of 1.5** (ordinary controls), on every input, as
     fdash's own frame is, with the dividing line inside. The author names them and writes no number.
   - Units divide a screen. What repeats inside an element (rows of a table) or stands in a control has its own size: gaps, separators, thin
     progress bars and grips have no units.
   - A `spacer` has no look and takes the room that is left, so what follows it goes to the other end. It works across and down, by what it stands in, and several
     share the room.
   - A border is fixed unless the author puts a `splitter` between two parts of a row or a column (owner, 2026-12-28). fdash keeps its place as long as the tab is open, as a share, and stores nothing.
     A plugin may keep the place itself, as the `value` of the splitter: it hears of a new one once at the end, and what it describes holds. One border has one owner, never both.
   - Parts of a row that lack room (`at_least`, 12 units without it) stand under each other. `hides` leaves one out, `details` lie over the rest.
     One function decides this for every user interface. The author names no widths of screens.
   - Loose parts stay simple: buttons and links that follow each other make a bar, fields that follow each other a grid. It is a rule of its own, not a rest of the older elements.
   - A `bar` only arranges. What may hide is a `menu`, a part of its own that stands in a bar, in the header or anywhere on the screen (owner, 2026-12-28). Its last actions go behind "..." first. One option of an action says otherwise (`show`): `always`
     in sight, or `never`, so always behind the dots; the main button is no exception. Behind the dots a switch has a tick. A bar that still lacks room wraps onto a second line, the header never does.
   - **What a plugin does not write is not there** (owner, 2026-12-28). It fills the `header` of its tab itself, with the name, a spacer, fields and menus as it likes. Without it there is none, fdash writes no name in its place, and there is
     no switch to turn it off. Only a window of its own always has a strip on top, with the name and the way back. fdash's own actions are in the menu of the tab, never between those of the plugin.
   - An author may write another arrangement for little room. fdash picks by the room there really is (24 units), not by the device, and does not ask the plugin.
3. **An opened file is the one way of reading for all plugin code on the server:** screens, tasks, operations, archives and renditions.
   - It has a name, a size, a range of its bytes (`read`) and its bytes one after another (`stream`). Both stay: a range fits in memory, a whole file does not.
   - Opening takes what fdash told about a file (an entry, an input, the file of an archive or a rendition), so it costs no message of its own.
   - What the code may read does not change: `fs: "read"` in a task, the inputs in an operation, the one given file in an archive and a rendition.
     New is that a screen may read, with `fs: "read"`.
   - In a screen, texts, images and bytes are drawn from it, and it can have a listener for its changes. fdash looks after a file only while it has a
     listener and the screen is in sight.
   - Pages in a frame keep addresses (`file.url`, `text.url`, `rendition.url`): a library as pdf.js and the browser itself read by address.
4. **A text is a reader over an opened file** (encoding, lines, counting), or a text of the plugin's own. What depends on what is seen (place, search,
   next match, selection) belongs to the view of the text. The plugin holds both by handles that always say how they are now. The bytes that are
   drawn never pass through the plugin. Places stay bytes of the original file, which ADR-0049 needs for an editor.
5. **Encodings are read by the core alone, with `encoding_rs` behind one crate of ours** that finds the encoding, decodes and lists the names; the
   search uses it too. The page knows UTF-8 and byte order marks itself, else it asks the core once and gets the name with the 128 upper characters of a
   single-byte encoding. The user can choose another: first UTF-8, Windows-1250, ISO-8859-2, Windows-1252, UTF-16 LE and BE. It takes Windows-1250 or
   ISO-8859-2 only when the words speak for it, else Windows-1252, and gets no hint of a country. Converting a file is the work of a plugin: a plan and a job.
6. **Shortcuts are named in the manifest**, with a title and a default key that may be empty. The user changes them in fdash. The plugin knows only the name, also in a page in a frame.
7. **Settings have their defaults in the manifest and nowhere else.** The core fills them in for the plugin's server code too, which today gets
   only what was saved. The code has the type; the test harness opens the screen with the manifest, so a name that does not fit fails there.
8. **The Rust SDK gets notation A:** a trait with `open` and `view`, handlers as methods, work as a value that a handler answers.
9. **There is one way to do a thing** (owner, 2026-12-28). A second one needs a clear reason and a use case. From that follow, for both SDKs:
   - Where an action goes when there is little room is one option (`show`), not two that say the opposite.
   - A handler in Rust answers one type: nothing, or work to be done.
   - The focus goes to an element by its name, as shortcuts do, never by its label.
   - The same things have the same names in Rust and TypeScript, the saved state of a tab included. Only the way of writing differs (`on_change`, `onChange`).
10. **A value that the user changes belongs to a `State<T>` of the screen, and an element is bound to it** (owner, 2026-12-28). In the TypeScript SDK; Rust gets it with its screens.
    - `bind(state)` is the usual way: the user changes the value, and nobody has to write a handler. A `State<T>` has `get()` and `set(value)`, and a `set` in a handler draws again as
      any change does. State is only for what an element changes by itself; a plain variable stays plain.
    - `value` with `on_change` is for a value that the plugin decides about: a computed "select all", a question before a change, a value that is corrected before it is
      kept. The compiler refuses both on one element.
    - `on_change` looks the same in both cases and gets the new value. With `bind` it is called after the value is written, so it is for what happens besides.
    - `bind` is made of `value` and `on_change` inside the SDK. The description, the core, the web app and the native app do not know of it. No macros in Rust.
11. **What is remembered is said in one place, and fdash stores it** (owner, 2026-12-28). `bind` stores nothing, and no element stores anything by itself: `rememberAs` at an
    element was considered and is out.
    - The screen names one object of states, below. fdash stores it after a change: on the server, for each user, for computers and phones apart, and apart from the settings
      and `kv`. It can be reset. The key is the name of the field, so an author writes no names as texts. A screen that remembers nothing writes none of it.

      ```rust
      struct Files { look: Look }
      #[derive(Default, Serialize, Deserialize)]
      struct Look { split: State<f64>, wrap: State<bool>, size: State<u32> }

      async fn open(cx: Cx<Self>) -> Result<Self> { Ok(Files { look: cx.remembered() }) }
      fn remember(&self) -> &Look { &self.look }

      ui.checkbox("Wrap").bind(&self.look.wrap);
      ui.number("Size").bind(&self.look.size).on_change(|this, _| this.reload());
      ui.checkbox("Select all").value(self.all_selected()).on_change(|this, on| this.select_all(on));
      ```

      ```ts
      const look = remembered({ wrap: state(true), size: state(14) });
      ui.checkbox("Wrap").bind(look.wrap);
      if (look.wrap.get()) { /* ... */ }
      look.wrap.set(false);
      ```
    - `savedState` takes states in the same form and keeps them for the tab: two lifetimes, one way of writing.

## What it means for other decisions

| ADR  | Change                                                                                                                                            |
| ---- | ------------------------------------------------------------------------------------------------------------------------------------------------- |
| 0050 | Holds. `row`, `column`, `line`, `bar`, `panel`, `details` replaced `split`, `toolbar`, `footer`. "Viewers stay pages" no longer holds             |
| 0051 | Holds. The scans serve the text and its view. The routes and `page.text` stay for pages                                                           |
| 0058 | The logic of reading and drawing holds. Point 6 (the plugin as a declaration) goes. The find row, the line row and following move into the plugin |
| 0059 | Holds for pages: PDF, SVG and those of other plugins. Images need no page loaded ahead once their viewer is a screen                              |
| 0053 | Holds. A screen saves settings for its device, and hears when they change                                                                         |

PDF stays a page, as it needs its own renderer. SVG stays a page, as it is markup and has to stay in a sandbox.

## Alternatives considered

- **A viewer declared in the manifest only, with options.** Then all logic is in fdash's element, and it is no plugin. Refused by the owner.
- **Encodings as a service plugin.** Each piece would pass through it, or a second copy of the file would be needed; without it a text is unreadable.
- **A general event "file changed" of fdash.** fdash would look after files nobody asks about. Refused by the owner.
- **A unit as the room of one control** (24 and 44 px). A slim line would be less than one, and a phone 412 px wide would have 9 units instead of 13.
- **Whole units only, with bars and lines of their own heights.** It was the first decision; a height that is no number of units is met again with each new part.
- **A bar of two units.** 44 px with a mouse, where the bar over a text had 32.
- **A unit of 24 px with a mouse,** which would meet WCAG 2.5.8 in a line by itself. The owner took 22 as in VS Code (OQ-20).
- **Quarters or pixels.** Every plugin would look a little different.
- **Units across from the font.** Nearer to the width of a text, but two meanings of one word, and square parts would not be square.
- **Separate calls for reading a path and a given file,** as today. The same code of a plugin needs two adapters (`archive-zip` has them).
- **The encodings' library in the web module.** It would grow from 112 to 271 KB compressed; its limit is 125.
- **A property that names a field of the screen,** so that fdash applies wrap or numbers at once and the plugin only hears of it. Left for later, if the delay is
  felt: the link would be a name that no compiler checks, the value would be in two places, and Find does not fit (a large text waits for Enter). It can be
  added without changing anything here.
- **Types made from the manifest at build time.** One more generator for a mistake that a test finds.
- **Three fixed places (header, content, footer).** Tried; rows and columns say the same with one way to write.

## Consequences

- The app loses its knowledge of the text viewer; another plugin can do all that the built-in one does.
- **Every action takes one round trip to the plugin,** 15 to 60 ms more for a click. Medians in ms, today against a WebAssembly plugin that composed a simpler
  viewer (`spike/text-by-plugin`; on the phone the two are opened in different ways):

| What                                    | Slow network        | Phone profile    |
| --------------------------------------- | ------------------- | ---------------- |
| 1 MB, first opening, plugin running     | 1172 / 1169         | 354 / 342        |
| 1 MB, first opening, plugin not running | 1172 / 1179         | 354 / 385        |
| 1 MB, later opening                     | 914 / 953           | 201 / 207 to 209 |
| Small file, later opening               | 70 / 105            |                  |
| "Numbers" in a small text               | 16 to 17 / 52 to 53 | about 20 / 40    |
| Next match                              | 53 / 106            |                  |

- A plugin in JavaScript that is not running costs 100 to 150 ms more, one in WebAssembly mostly 5 to 25. So built-in viewers are written in Rust.
- The plugin's process holds 3 MB of private memory in WebAssembly and 47 MB in Node, and does not grow with the text.
- The library of encodings adds 0.25 MiB to the core and nothing to the web module.
- **Without the plugin or the connection the bar does not work,** which today it does. The loaded text stays, with scrolling, selecting and copying. The bar's
  controls are disabled and a line says why, with a button to try again; then the screen opens with what it kept, at the same place.
- Plugins that read files change once, and `source.read` goes ([plan](../progress/viewers-as-plugins-plan.md) "Reading").
- Scrolling, selecting, copying and typing take no round trip.
- Every user interface has to draw five parts for the arrangement, a text and an image. The native app needs no viewer of its own.
- It is more work, not less code: about 270 lines leave `text-model`; the handles, the listener, the settings and the SDK are new.
- Work in steps: [plan](../progress/viewers-as-plugins-plan.md).
