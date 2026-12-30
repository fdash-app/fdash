# fdash-plugin-sdk

What a plugin of [fdash](https://github.com/fdash-app/fdash) in Rust is written with. Apache-2.0, so a plugin may
use any licence. fdash's own plugins `checksum`, `renditions`, `archive-zip` and `text-viewer` use it.

It is not on crates.io yet, and its API may still change. Its version counts its own changes. The version of the
plugin API it is made for is `PLUGIN_API_VERSION`; the `api` range in a plugin's manifest starts there (`^0.7.2`).

A type implements `Plugin` and the trait of each interface it offers, and `export!` makes a component of it:

```rust
use fdash_plugin_sdk::commands::{Action, CommandRequest, Commands, Message, MessageLevel};
use fdash_plugin_sdk::failure;
use fdash_plugin_sdk::types::{CallInfo, ErrorCode, PluginError};

struct Hello;

impl fdash_plugin_sdk::Plugin for Hello {
    const REQUIRES: &'static [&'static str] = &["commands"];
}

impl Commands for Hello {
    async fn invoke(_call: CallInfo, request: CommandRequest) -> Result<Action, PluginError> {
        match request.command_id.as_str() {
            "hello.count" => {
                let text = format!("{} selected", request.selection.len());
                Ok(Action::ShowMessage(Message { level: MessageLevel::Info, text }))
            }
            other => Err(failure(ErrorCode::Unsupported, format!("Unknown command '{other}'"))),
        }
    }
}

fdash_plugin_sdk::export!(Hello: commands);
```

- The interfaces are those of `packages/contracts/wit`; `docs/plugins.md` describes them, the manifest and the limits.
- `OpenFile` is the one way to read a file: `OpenFile::at` in a task or an operation, `of_mount` for an archive,
  `of_rendition` for a rendition. In a screen `cx.open_file(&path).await` answers an `OpenScreenFile`, which reads in the same way and
  also says when the file changes.
- `open_text(&file)` gives the text of either, whatever its encoding is: `text.lines()` and `lines.next().await?`.
- `files`, `outputs`, `Incoming` and `Outgoing` are the streams; dropped before its end, an outgoing one
  fails for its reader.
- `offered("log")` tells whether fdash has a capability that the plugin only uses (`Plugin::USES`).
- While a call waits, fdash may make others: no borrow of shared state may live across an `.await`.
- A panic ends the plugin's process. Return a `PluginError` instead (`failure`).

## Screens that fdash draws

A type implements `Screen`: `open` answers the state, `view` writes what the screen shows now, and each thing the user can do is a method.
What there is to show, how it is arranged and the limits are the same as in TypeScript: "Described screens" in `docs/plugins.md`. `samples/` has a
screen for each sample there.

```rust
use fdash_plugin_sdk::screen::{Area, Cx, Result, Screen, State, Work};

pub struct Greeting {
    name: State<String>,
}

impl Screen for Greeting {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let name = cx.kv().get("name").await?.unwrap_or_default();
        Ok(Self { name })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.header(|header| header.title("Greeting"));
        ui.text_field("Your name").bind(&self.name);
        ui.button("Save").on_press(Self::save).primary();
    }
}

impl Greeting {
    fn save(&mut self) -> Work<Self> {
        let name = self.name.get();
        Self::work(async move |cx| cx.kv().set("name", name).await)
    }
}
```

A longer one, with a bar, a table and the details of the row under the cursor, a dialog, and what the tab keeps:

```rust
use fdash_plugin_sdk::screen::{Area, Bar, Cx, Result, Screen, State, Work};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
struct Note {
    id: u32,
    title: String,
    text: String,
    stars: u32,
}

/// What this tab keeps for the next time it is opened.
#[derive(Default, Serialize, Deserialize)]
struct Saved {
    query: State<String>,
    only_starred: State<bool>,
}

pub struct Notes {
    all: Vec<Note>,
    saved: Saved,
    chosen: Option<u32>,
    is_open: bool,
    /// The title of the note in the dialog, as long as it is open.
    new: Option<State<String>>,
}

impl Screen for Notes {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            all: cx.kv().get("notes").await?.unwrap_or_default(),
            saved: cx.saved_state(),
            chosen: None,
            is_open: false,
            new: None,
        })
    }

    fn saved_state(&self) -> impl Serialize {
        &self.saved
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.header(|header| header.title("Notes"));
        ui.bar(|bar| self.tools(bar));
        ui.row(|row| {
            row.table("Notes", self.shown(), |note| &note.id)
                .columns(|columns| {
                    columns.column("Title", |note| &note.title).sort().wide();
                    columns.column("Stars", |note| note.stars).sort();
                })
                .empty("No notes")
                .on_cursor(Self::choose)
                .on_open(|this, _| this.is_open = true);
            if let Some(note) = self.chosen() {
                row.details(&note.title, &note.id, |ui| Self::note(ui, note))
                    .on_close(|this| this.is_open = false)
                    .open(self.is_open);
            }
        });
        if let Some(title) = &self.new {
            ui.dialog("New note", |ui| {
                ui.key("title").text_field("Title").bind(title);
                ui.button("Create").on_press(Self::create).primary();
            })
            .on_close(|this| this.new = None);
        }
    }
}

impl Notes {
    fn tools(&self, bar: &mut Bar<Self>) {
        bar.text_field("Search").bind(&self.saved.query);
        bar.checkbox("Starred").bind(&self.saved.only_starred);
        bar.spacer();
        bar.button("Add").on_press(Self::begin).primary();
    }

    fn note(ui: &mut Area<Self>, note: &Note) {
        ui.number_field("Stars")
            .value(note.stars)
            .on_change(|this, stars| this.change(|note| note.stars = stars))
            .max(5);
        ui.text_field("Text")
            .value(&note.text)
            .on_change(|this, text| this.change(|note| note.text = text))
            .multiline();
    }

    fn shown(&self) -> Vec<&Note> {
        let (query, only_starred) = (self.saved.query.get(), self.saved.only_starred.get());
        let shown = self
            .all
            .iter()
            .filter(|note| note.title.contains(&query) && (note.stars > 0 || !only_starred));
        shown.collect()
    }

    fn chosen(&self) -> Option<&Note> {
        self.all.iter().find(|note| Some(note.id) == self.chosen)
    }

    /// A handler of a table gets the key of the row as it stands on the wire: a text.
    fn choose(&mut self, key: String) {
        self.chosen = key.parse().ok();
    }

    fn change(&mut self, change: impl FnOnce(&mut Note)) -> Work<Self> {
        let chosen = self.chosen;
        if let Some(note) = self.all.iter_mut().find(|note| Some(note.id) == chosen) {
            change(note);
        }
        self.store()
    }

    fn begin(&mut self) -> Work<Self> {
        self.new = Some(State::default());
        Self::focus("title")
    }

    fn create(&mut self) -> Work<Self> {
        let title = self.new.as_ref().map(State::get).unwrap_or_default();
        if title.is_empty() {
            return Self::refuse("Give it a title");
        }
        let id = self
            .all
            .iter()
            .map(|note| note.id + 1)
            .max()
            .unwrap_or_default();
        let text = String::new();
        self.all.push(Note {
            id,
            title,
            text,
            stars: 0,
        });
        self.new = None;
        self.store()
    }

    fn store(&self) -> Work<Self> {
        let all = self.all.clone();
        Self::work(async move |cx| cx.kv().set("notes", all).await)
    }
}
```

The component offers the interface `screens` and hands each screen of its manifest to its type:

```rust
impl Screens for Hello {
    async fn run(call: CallInfo, request: ScreenRequest) -> Result<(), PluginError> {
        match request.screen_id.as_str() {
            "hello.greeting" => screen::run::<Greeting>(call, request).await,
            other => Err(failure(ErrorCode::Unsupported, format!("Unknown screen '{other}'"))),
        }
    }
}

fdash_plugin_sdk::export!(Hello: screens);
```

- **A line of the view is always written in one order:** a key where one is needed, the label, the value or what is inside, the handler, options.
- **A field** is bound to a `State` (`.bind(&self.name)`), or it shows a value and its handler decides (`.value(self.all()).on_change(Self::take_all)`).
  What no element changes by itself is a plain field of the struct.
- **A handler** gets `&mut Self`. It answers nothing, or work: `Self::work(async move |cx| ...)`. The state is not borrowed while work waits, so take copies
  of what it needs before it, and change the state afterwards in `cx.update(|this| ...)`. `Self::refuse("Not a year")` says at the element why it does not
  count. Where only some branches have work the others answer `Self::nothing()`.
- **`?` stands in `open` and in work**, inside `Self::work(async move |cx| { ...; Ok(()) })`, and takes any error. Its text stands at the button, the
  field or the cell. A handler itself answers no `Result`: what may fail there goes into the work, or into `Self::refuse(error.to_string())`.
- **`fn saved_state(&self) -> impl Serialize`** is for this tab, **`fn remember(&self) -> impl Serialize`** for this user, and both answer a reference to a
  part of the state (`&self.saved`). Write `impl Serialize` as it stands here; with the type itself (`-> &Saved`) the compiler warns. Read them in
  `open` with `cx.saved_state()` and `cx.remembered()`: with only one of the two nothing is kept, and the log says so.

  ```rust
  #[derive(Serialize, Deserialize)]
  struct Look {
      wrap: State<bool>,
      width: State<f64>,
  }

  // `#[derive(Default)]` is enough where all begin as `false`, 0 or empty.
  impl Default for Look {
      fn default() -> Self {
          Self { wrap: State::new(true), width: State::new(25.0) }
      }
  }

  // In `impl Screen`:
  async fn open(cx: Cx<Self>) -> Result<Self> {
      Ok(Self { look: cx.remembered() })
  }

  fn remember(&self) -> impl Serialize {
      &self.look
  }
  ```

  - What is remembered is how the user likes the screen: fdash stores each field under its name on the server, for computers and phones apart, until the user takes "Reset the view".
    Nothing has to be told to it: what a field has after a handler is compared with what fdash has.
  - A field that cannot be read any more, as an older version kept it as another type, stays as it begins. A choice that the bound select or filter does not
    have (yet), or a border out of its place, is shown as the beginning; the kept one stays until the user or your code changes the state, and is shown once it is offered.
  - Answer all fields each time: fdash drops the value of a name that is not there at the next change. So no `skip_serializing_if` in it. A state inside
    an enum (but not directly in an untagged one) or under `#[serde(flatten)]` is kept, too, but does not know its beginning: it has the kept value though the element cannot show it.
  - Where one state is bound to two elements with different choices, each shows what it can, and the state has what the last one shows.
- **The cursor goes to an element by its key**: `ui.key("title").text_field("Title")` and `Self::focus("title")` in a handler, `cx.focus("title")` in `open` and in work.
- **A text of any size** is a view of it, made once in `open` and shown with `ui.text_view("Log", &self.view)`:

  ```rust
  let file = cx.open_file(&path).await?;
  let view = text_view(&open_text(&file)); // or open_text("A text of your own"), with `text.set("Another one")` in a handler

  // In `fn view`:
  ui.text_view("Log", &self.view).follow(&self.follow).search(self.is_finding.then_some(&self.find));
  ui.button("Next match").does(self.view.find_next());
  ```

  - The options `wrap`, `line_numbers`, `break_lines_after` (bytes, from 1,024 to 16,384; 2,048 without it), `encoding` (what the user chose of `encodings()`), `follow`, `search` and `match_case` take a value or a `&State`, which the element only reads. With `None` the search is over.
  - What a view does (`find_next`, `find_previous`, `stop_search`, `find_match`, `go_to`, `go_to_line`, `go_to_end`, `select`) is the answer of a handler, or work waits for it:
    `view.go_to_line(5).await?` on a clone of the view, which is the same one. Without either nothing happens, and the compiler warns.
  - `self.view` says the `place`, `line`, `selection`, `search`, `counting` and `problem`; the text says its `encoding`, `size`, and whether it `is_binary`, `has_broken` bytes, `is_small` or `is_encoding_guessed`; `encoding_name(...)` is what to call an encoding.
  - `.does(...)` at a button, and at a text field for Enter, stands in place of `on_press` and `on_submit` for the four acts without a choice: `find_next`, `find_previous`, `stop_search`,
    `go_to_end`. fdash does it itself, also while the plugin is busy.
  - `ui.text_place(&self.view)` says where the user is, in a line, a bar or anywhere else.
  - All else is as in ["Texts in a screen"](https://github.com/fdash-app/fdash/blob/main/docs/plugins.md#texts-in-a-screen).
- **A text to edit** is made of the text of a file, once in `open`, and shown with `ui.text_edit("Notes", &self.edit)`:

  ```rust
  let edit = text_edit(&open_text(&file));

  // In `fn view`:
  ui.button("Save").shortcut("save").does(self.edit.save());
  ui.text_edit("Notes", &self.edit).wrap(true);
  ```

  - fdash keeps what is typed, undoes it, saves the file and says what the user has to know of it. The plugin hears facts (`is_changed`, `is_saving`, `can_undo`, `line`, `encoding`, ...), never the text.
  - `save`, `save_directly`, `undo`, `redo` and `to_utf8` go to `.does(...)`, with `find_next`, `find_previous`, `stop_search` and `go_to_end`. fdash disables such a button while it would do nothing. `go_to_line`, `go_to` and `select` are the answer of a handler, as for a view.
  - All else is as in ["Texts to edit"](https://github.com/fdash-app/fdash/blob/main/docs/plugins.md#texts-to-edit).
- **The header and menus:** `ui.header(|header| ...)` fills the header of the tab as a bar; a screen without it has none, so write the title. `Self::menu(|menu| ...)` makes a menu on its own, and
  `.menu(...)` of a header, a bar or the screen puts it there. What lacks room in it goes behind "…"; `.show(Show::Always)` keeps an action in sight, the main button too, and `Show::Never` always hides it:

  ```rust
  // In `fn view`:
  ui.header(|header| {
      header.title(self.file.display_name());
      header.spacer();
      header.menu(self.tools());
  });

  fn tools(&self) -> Menu<'_, Self> {
      Self::menu(|menu| {
          menu.button("Find").on_press(Self::find).icon(Icon::Search).show(Show::Always).open(self.is_finding);
          menu.checkbox("Wrap").bind(&self.wrap).show(Show::Never);
          menu.select("Encoding", encodings()).bind(&self.encoding).show(Show::Never);
      })
  }
  ```

  All else is as in ["The header"](https://github.com/fdash-app/fdash/blob/main/docs/plugins.md#the-header) and ["Menus"](https://github.com/fdash-app/fdash/blob/main/docs/plugins.md#menus).
- **What things mean:** `.tone(Tone::Warning)` at a text, a title, a banner, a bar, a header, a line, a section, a `Fact`, a `Cell` and a `Choice`, `.badge_tone(...)` at a `Card`; `.strong()` at a text and a `Cell`, and
  `.announce()` at a text that a screen reader says when it changes. They go together: `ui.text("Saved").tone(Tone::Success).strong().announce()`. All else is as in
  ["What things mean"](https://github.com/fdash-app/fdash/blob/main/docs/plugins.md#what-things-mean).
- **Bars and details:** `ui.bar(...)` is a line of controls, wherever it stands, at the top or at the end of the screen. A list with the details of what was
  chosen in it is `ui.row(...)` with a table and `row.details(...)`.
- **A method that writes parts** takes `&mut Area<Self>`, `&mut Bar<Self>` or what else holds them. One for an area and a bar takes
  `&mut impl Controls<Self>`. Above one that is called several times for the same container write `#[track_caller]` (see below).
- **Numbers** show all their digits: `u64` and `i64` exactly, an `f32` with its own (0.1). Only `min` and `max` are compared as `f64`, so above 2^53 a limit
  may be off by its last digits. NaN and the infinities are no numbers a user can type, so a field or
  a cell with one is empty, and sorted it stands with the empty ones. A cell that says more than its number is `Cell::number(stars).tone(Tone::Warning)`.
- **`cx`** is there in `open` and in work: `kv`, `settings`, tasks, files, `after` and the listeners (`on_job`, `on_plan`, `on_files_dropped`,
  `on_settings_changed`, `on_close`). A file that you opened has a listener of its own, `file.on_change(&cx, ...)`. `cx.update` in `open` or inside a handler is a mistake and ends the plugin, as the state is not free there.
- In a plugin of screens add `[profile.release.package."*"]` with `opt-level = "s"` to its `Cargo.toml`: the SDK and all else beside your own code is made for
  size then. The file is about a quarter smaller, fdash compiles it faster the first time, and a table with 100,000 rows answers as fast.

### The screen of a viewer

A screen that the manifest names at a viewer gets its file from `cx.viewer()`. [The guide](../../docs/plugins.md#the-screen-of-a-viewer) says what fdash does
for it, and `samples/src/facts.rs` is a whole one:

```rust
async fn open(cx: Cx<Self>) -> Result<Self> {
    let viewer = cx.viewer()?;
    let text = beginning(&viewer).await?;
    Ok(Self { viewer, text, saved: cx.saved_state() })
}

fn view(&self, ui: &mut Area<Self>) {
    let next = self.viewer.around().next;
    let is_last = next.is_none();
    ui.button("Next")
        .on_press(move |this| this.go(next.clone()))
        .repeats()
        .shortcut("next")
        .disabled(is_last);
    ui.text(self.viewer.file().display_name());
    ui.text(&self.text);
}

fn go(&mut self, to: Option<Neighbour>) -> Work<Self> {
    let Some(to) = to else { return Self::nothing() };
    let viewer = self.viewer.clone();
    Self::work(async move |cx| {
        viewer.show(&to).await?;
        cx.update(|this| this.text.clear());
        let text = beginning(&viewer).await?;
        cx.update(|this| this.text = text);
        Ok(())
    })
}
```

- **`viewer.file()` is always the file shown now.** One that is gone, also when the screen opens, has the reason as its `problem()`. A listener is of
  one file, so call `on_change` again for what `show` answers.
- **`viewer.show(&to)` comes first in the work,** before anything else that waits: then no press is lost while a file opens.
- **Clear what you read of the file before right after it,** as above and before anything else that waits: the screen is drawn while you read, and would show
  the old content under the new name.
- **What is saved belongs to one file.** So when `show` goes to another one, the States that `cx.saved_state()` gave in `open` are as in the
  beginning again, without a line of yours. That works for States only: the first opening fails with the name of any other field, such as an `opened: u32`.
  Write each State always (no `skip_serializing_if`), and put an `Option` or an enum into one State as a whole, as in `State<Option<u32>>`: fdash
  cannot begin anew what is missing in the beginning, so it saves nothing for the next file then, and the log names the field.
  What `cx.remembered()` gave stays, as the look belongs to all files.
- **What the user did to the file before is refused** and told when they had not seen the next one yet: in fields with their Enter, cells, selected rows, chosen
  cards and moved borders, and with buttons that `confirm` or are a `danger`, or were for that file. The rows of a list or table count as one here: a late press in a row can be refused because the same button asked first in another row. A refused text does not stay in the field either. Other buttons and shortcuts count, as they may step, and so does an element bound to a State of
  `cx.remembered()`; one with `on_change` never counts as the user's, whatever its handler changes.
- **`.repeats()`** lets a held key press the button again, and leaves out what comes while the last press is at work. At a shortcut without a button it is
  `keys.on("next", ...).repeats()`, and at a field `.on_submit(...).repeats()`, for a held Enter. A button that asks with `confirm` or is a `danger` cannot have it: a held key would answer and delete.

### Which part is which

A part is known by the file and the line that writes it, so a label may change and parts may come and go around it. Where the same line writes several into one
container they are counted, and the third one stays the third one. When one before it comes or goes, or they change their order, what the user types would get
to another one. The log says so once when it happens (`.log()` in a test). So:

- In a loop give each a key: `ui.key(&file.path).text_field(...)`.
- Above a method that is called several times for one container write `#[track_caller]`. Its parts are known by the line that calls it then:

  ```rust
  #[track_caller]
  fn year(ui: &mut Area<Self>, label: &str, year: &State<u32>) {
      ui.number_field(label).bind(year);
  }
  ```

  The parts that one call writes are counted, so one of them that is not always there stands last or has a key.

The lines move when the plugin is changed. Nothing that is stored depends on them: `saved_state` and `remember` go by the names of their fields. A text that
the user had typed but the plugin had not taken when the plugin was updated goes back into the field only where the same line still writes it; otherwise fdash
shows it as not stored. A key keeps the field across versions. A border that the user moved and a section they folded begin again in that case; bind the
border to a `State` to keep it.

### What differs from TypeScript

| TypeScript                                                                     | Rust                                                         | Why                                                                                 |
| ------------------------------------------------------------------------------ | ------------------------------------------------------------ | ----------------------------------------------------------------------------------- |
| Parts are values in a list                                                     | Methods of what holds them: `ui.row(\|row\| ...)`            | The compiler knows `this` in a handler, and what may stand where                    |
| Options are an object, `key` among them                                        | Methods after the handler; `ui.key(...)` before the part     | Rust has no named arguments; the key has to be there when the part is made          |
| A part without a key is known by its place                                     | By the line that writes it                                   | A part that is left out needs no `false` in its place                               |
| A handler may `await`                                                          | It answers `Self::work(...)`                                 | The state cannot stay borrowed while others change it                               |
| A handler throws                                                               | `Self::refuse("...")`, and `?` in work                       | Rust has no exceptions                                                              |
| A handler of a table gets the row                                              | It gets the key of the row; `on_edit` gets `&mut` the row    | The row belongs to the state that the handler changes                               |
| `onEdit` at any column                                                         | Only in `editable_table`, which is told where the rows are   | As above                                                                            |
| `required`, `integer` of a number field                                        | The type: `u32`, `Option<f64>`                               | It says the same                                                                    |
| Options of a select are objects                                                | Pairs `(value, "Label")`, or `Choice`                        | Shorter                                                                             |
| `onCollapse` at each group and at the rows                                     | One at the table, with the key                               | Groups borrow from the state, handlers do not                                       |
| `showFile(path, { open: true })`, `openSettings(property)`, `kv.list(prefix)`  | `open_in_viewer`, `open_setting`, `list_from`                | No optional arguments                                                               |
| `file.onChange(listener)` of an opened file                                    | `file.on_change(&cx, listener)?`, in `open` or in work       | `cx` says whose state the listener gets                                             |
| `view.findNext()` of a text does it at once                                    | A handler answers it, or `.await?` in work                   | One way for all that a handler does; what it only calls would be lost in silence    |
| `ui.button("Next", view.findNext)`: fdash does it without the plugin           | `ui.button("Next").does(self.view.find_next())`              | An act is a value here, and a handler is a closure                                  |
| Sorting by `Intl.Collator`                                                     | An order of its own: letters without case, digits as numbers | A component has no tables of languages; accented letters stand at their base letter |
| A column with numbers and texts is sorted by what is shown                     | Its numbers stand before its texts                           | An order in which both kinds have their place is the same whatever else is there    |
| A handler or a view that throws leaves the screen as it was                    | A panic ends the plugin's process, with all its screens      | A component cannot catch a panic; answer `Self::refuse(...)` or an error            |
| `kind: "number"` at a column, whose cells with more have a `text`              | `Cell::number(stars).info("of 10")`                          | The type says that the column is one of numbers                                     |
| `remembered({ ... })` is one call, and so is `savedState`                      | `cx.remembered()` in `open` and `fn remember`                | The compiler needs the type for reading, and fdash the values after each change     |
| A `Set` or a `NaN` in what is kept is an error                                 | What serde writes is kept: a `NaN` as `null`                 | serde has one way of writing each type                                              |
| `null` is kept for an emptied value                                            | `None` of an `Option`                                        | The type says what may be empty                                                     |
| `viewerScreen(({ file, viewer }) => ...)`                                      | `cx.viewer()?` in `open` of any screen                       | One trait for all screens; without a file it is an error                            |
| `file`, then what `viewer.show(to)` answered                                   | `viewer.file()` is the shown one, after a step too           | The view asks for it instead of keeping it                                          |
| `repeats: true` at a button or a field, `{ run, repeats: true }` at a shortcut | `.repeats()` at all three                                    | As with other options                                                               |
| Timers and "this view is slow" by the clock                                    | Timers may be late while messages come; no such warning      | A component has no clock                                                            |
| `openScreen` runs tasks with a harness                                         | A task gets a number and waits for `.job(...)`               | The harness for tasks is one for plugins in JavaScript                              |
| `test.type(...)`, manifest of the harness                                      | `.enter(...)`, `Options::shortcuts`                          | `type` is a word of the language                                                    |
| `test.shortcut(name, { held: 5 })`                                             | `.hold_shortcut(name, 5)`                                    | No optional arguments                                                               |

The codes of errors are the same in both: `error.code()` answers `Some("notFound")` where `error.code` is `"notFound"`, and a `PluginError` has them as
`ErrorCode::NotFound`. Only what the user interface refuses, such as `cancel_task`, has the codes of the core in both, such as `NOT_FOUND`.

### Testing a screen

With the feature `testing` of this crate (`[dev-dependencies]`):

```rust
use fdash_plugin_sdk::screen::testing::{Options, open_screen};

#[test]
fn stores_the_name() {
    let mut screen = open_screen::<Greeting>(Options::default().kv("name", "Ada"));
    screen.enter("Your name", "Grace");
    screen.press("Save");
    assert_eq!(screen.kv("name"), Some("Grace".into()));
}
```

Things are found by what the user reads, and what is not there ends the test with what is. No test waits: `.pass(1000)` lets a second go by.

The files that `cx.open_file` opens are invented: `Options::default().content(&path, "one line")` before the screen opens, then `.change_file(&path, "two")` and
`.remove_file(&path)`, which a listener hears of. A file nobody gave does not exist. What the manifest lets the plugin read is not checked. It is simpler than
fdash in other ways too: a change is told at once and not after about a second, also while nobody would see the screen; any number of files is read at
once, where fdash lets eight and the others wait; there are no folders; and a file is of the time 0, then 1, 2 and so on after each change.

The screen of a viewer is opened with `.file(&path)`, one of them. The list around it has all files of its folder by their names, or those of `.list([...])`;
`.change_list([...])` is the user who sorts or filters it. `.hold_shortcut("next", 5)` keeps a key down, and the keyboard says it five times more.

## Building

Built for `wasm32-unknown-unknown` as a `cdylib`, the module becomes a component with
`tooling/rust-plugins/component` of the repository, or with `wasm-tools component new`.
