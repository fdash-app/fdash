# fdash-plugin-sdk

What a plugin of [fdash](https://github.com/fdash-app/fdash) in Rust is written with. Apache-2.0, so a plugin may
use any licence. fdash's own plugins `checksum`, `renditions` and `archive-zip` use it.

It is not on crates.io yet, and its API may still change. Its version counts its own changes. The version of the
plugin API it is made for is `PLUGIN_API_VERSION`; the `api` range in a plugin's manifest starts there (`^0.6.3`).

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
  `of_rendition` for a rendition.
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
- **`?` takes any error**, and its text stands at the button, the field or the cell.
- **`fn saved_state(&self)`** is for this tab, **`fn remember(&self)`** for this user; read them in `open` with `cx.saved_state()` and `cx.remembered()`.
  fdash has no place yet for what is remembered (ADR-0060, 11): until then `remembered()` answers the beginnings.
- **`cx`** is there in `open` and in work: `kv`, `settings`, tasks, files, `after` and the listeners (`on_job`, `on_plan`, `on_files_dropped`,
  `on_settings_changed`, `on_close`). `cx.update` in `open` or inside a handler is a mistake and ends the plugin, as the state is not free there.
- In a plugin of screens `opt-level = "s"` in the release profile makes the file about a third smaller.

### Which part is which

A part is known by the line of the code that writes it, so a label may change and parts may come and go around it. Where the same line writes several, in a
loop or in a method that is called twice for one container, they are counted, and the third one stays the third one. If their order can change, give each a
key: `ui.key(&file.path).text_field(...)`. Otherwise what the user types stays at the place and gets to another row. The log says so once when it
happens (`.log()` in a test).

The lines move when the plugin is changed. Nothing that is stored depends on them: `saved_state` and `remember` go by the names of their fields. A text that
the user had typed but the plugin had not taken when the plugin was updated goes back into the field only where the same line still writes it; otherwise fdash
shows it as not stored. A key keeps the field across versions. A border that the user moved and a section they folded begin again in that case; bind the
border to a `State` to keep it.

### What differs from TypeScript

| TypeScript                                                                    | Rust                                                         | Why                                                                                 |
| ----------------------------------------------------------------------------- | ------------------------------------------------------------ | ----------------------------------------------------------------------------------- |
| Parts are values in a list                                                    | Methods of what holds them: `ui.row(\|row\| ...)`            | The compiler knows `this` in a handler, and what may stand where                    |
| Options are an object, `key` among them                                       | Methods after the handler; `ui.key(...)` before the part     | Rust has no named arguments; the key has to be there when the part is made          |
| A part without a key is known by its place                                    | By the line that writes it                                   | A part that is left out needs no `false` in its place                               |
| A handler may `await`                                                         | It answers `Self::work(...)`                                 | The state cannot stay borrowed while others change it                               |
| A handler throws                                                              | `Self::refuse("...")`, and `?` in work                       | Rust has no exceptions                                                              |
| A handler of a table gets the row                                             | It gets the key of the row; `on_edit` gets `&mut` the row    | The row belongs to the state that the handler changes                               |
| `onEdit` at any column                                                        | Only in `editable_table`, which is told where the rows are   | As above                                                                            |
| `required`, `integer` of a number field                                       | The type: `u32`, `Option<f64>`                               | It says the same                                                                    |
| Options of a select are objects                                               | Pairs `(value, "Label")`, or `Choice`                        | Shorter                                                                             |
| `onCollapse` at each group and at the rows                                    | One at the table, with the key                               | Groups borrow from the state, handlers do not                                       |
| `showFile(path, { open: true })`, `openSettings(property)`, `kv.list(prefix)` | `open_file`, `open_setting`, `list_from`                     | No optional arguments                                                               |
| Sorting by `Intl.Collator`                                                    | An order of its own: letters without case, digits as numbers | A component has no tables of languages; accented letters stand at their base letter |
| Timers and "this view is slow" by the clock                                   | Timers may be late while messages come; no such warning      | A component has no clock                                                            |
| `openScreen` runs tasks with a harness                                        | A task gets a number and waits for `.job(...)`               | The harness for tasks is one for plugins in JavaScript                              |
| `test.type(...)`, manifest of the harness                                     | `.enter(...)`, `Options::shortcuts`                          | `type` is a word of the language                                                    |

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

## Building

Built for `wasm32-unknown-unknown` as a `cdylib`, the module becomes a component with
`tooling/rust-plugins/component` of the repository, or with `wasm-tools component new`.
