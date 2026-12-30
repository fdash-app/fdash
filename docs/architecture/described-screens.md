# Described screens

Part of the [architecture overview](../architecture.md). A plugin may describe a screen as data, and fdash draws it
(ADR-0050). Web pages stay for what the elements cannot say ([Plugin pages](plugin-pages.md)). How to write
one is in [Writing fdash plugins](../plugins.md#described-screens); why it is written so, in
[the notations compared](described-screens-notation.md).

## The layers

| Layer        | What it does                                                                      | Where                                                                                                         |
| ------------ | --------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------- |
| Definition   | Elements, messages, updates, limits as zod schemas                                | `packages/contracts/src/screens/`                                                                             |
| Writing      | Runs the author's function, compares two drawings, sends what changed             | `packages/plugin-sdk/src/screen/`, in Rust `packages/fdash-plugin-sdk/src/screen/`                            |
| Passing on   | Sessions, access, sizes; it looks into no element                                 | `rust/crates/application/src/screens/`, `use_cases/plugin_screens.rs`, `adapters/src/plugins/screen_calls.rs` |
| Interpreting | Keeps the screen as the user has it, decides what keys, clicks and the width mean | `packages/web-core/src/screens/`                                                                              |
| Drawing      | Turns the elements into controls                                                  | `apps/web/src/ui/screens/`, with the controls of `packages/ui-kit`                                            |

**A drawing in another framework replaces only the last row.** The one before it has no React, no DOM and no clock of its own. In
another language it has to be written again, and the shared cases below say whether it is right.

## How a session goes

1. A tab of the kind `page` holds a screen (manifest `contributes.screens`). When it is seen first, `ScreenClient` makes a session
   id and asks `POST /plugins/:id/screens/:screenId`. The core starts the plugin's process if needed and calls the
   function `screens.run` of the plugin, which goes on as long as the screen is open.
2. The plugin asks for messages with `screen.next` and answers with `screen.update`. The core hands an update on as the event
   `screen.changed` with the session id to the windows of the same user; only the one that opened the session takes it.
3. The user interface sends what happened with `POST ../messages`, numbered from 1 without a gap. `DELETE ../:screenId?session=`
   ends the session. One that nobody was heard of for 120 seconds is closed too; the user interface says every 45 seconds that it
   is there. A page that goes away (loaded again, its window closed) says so in its last request (`leaving`), with what was typed
   last; the core then closes the session 10 to 15 seconds later unless it hears of it again, as when "Back" shows the page as it
   was. That page says it is there once more when all it sent before is answered, because the core keeps to the last it hears. So sessions of a page that is loaded again and again do not fill the memory of the plugin's process. Without that request
   (the browser crashed, or the last words were too long for one that outlives its page) the 120 seconds hold. What the plugin
   still works on when the session closes is cut.
4. Closing the tab ends it. A tab behind another one goes on.

Limits are in `SCREEN_LIMITS`: a description comes from plugin code, which may be broken. The core checks only the bytes; the
user interface checks each update against the schema and ends the screen with the reason when it is wrong.

### After a crash

The last drawing stays, and nothing reaches the plugin. The screen is opened again with what it saved (`saveState`, kept with the
tab, at most 16 KiB). The core refuses to open a plugin that just crashed with `details: { reason: "restarting", retryAfterMs }`. After
four attempts in a row the user is asked: again, or without the saved state, which may be what is wrong.

### Settings of the plugin

`settings` in the code of a screen answers the values for the kind of device the screen was opened on (ADR-0053): the core remembers it with the
session. A change, in whatever window, reaches the screen as the message `settings`, which `ScreenClient` makes from the event
`plugin.settings.changed`. When a foldable becomes a phone or back, an open screen keeps the values of before until it is opened again.
`saveSettings` in its code saves for the same kind of device (host function `settings.set`); the screen hears of its own change by the same way.
`openSettings` shows the plugin's own page of the settings.

### Files of a screen

The code of a screen reads files with `files.stat`, `files.readFile` and `files.readText` and hears of changes with `files.changes`, all in the running call of `screens.run`
There are no handles in the core: "opened" is an object of the SDK (`screen/open-files.ts`), and what the core keeps ends with the session.

- **Asked at each use.** `FilesForScreen` (`use_cases/plugin_screen_files.rs`) asks the capability, the permission and `AccessPolicy` for the plugin and for the user who opened
  the screen, at each read and each look. A list of a folder is refused: a screen may read files, tasks go through folders.
- **`files.changes` is one question for all files of a screen.** It waits until a file is another than what it told last, and answers those. A new question ends the
  one before. Size, time, identity (another file may have the size and time of the old one) and the reason why a file cannot be read are compared, so nothing is told twice and a file that came back is news.
- **How often** (`adapters/src/plugins/plugin_process/watched_files.rs`): each file has a rest of its own, `rest_after_look` in `fdash-contracts`: a second, and
  as long as the look took when that was longer, at most 10 seconds.
  Screens with the same file share a look younger than a second (`FileLooks`); access is still asked for each.
- **Only while it is seen.** The page says with `seen` in its messages whether the user sees the screen: its tab is in front and its window is visible. Unseen, or while the
  page goes away, nothing is looked at; back in sight, at once. A page that never says it (one loaded before an update of fdash) might be looked at or not, so its files
  are looked at every 30 seconds: news come late, and a forgotten tab costs little.
- **A disk that sleeps.** fdash cannot ask a disk whether it sleeps, and there is no way to look at a file that surely leaves it asleep. The system often answers
  from its memory, but nothing promises it. So a listener on a file of such a disk may wake it once or keep it from sleeping, as long as the user sees the
  screen, and no longer. The tests have a slow file in the adapter for it, not a real disk.
- **A disk that hangs.** The files are looked at side by side, at most 8 at a time. A look that waits holds up only those who wait for the same file; one that never
  ends is not begun again, and its file is silent until the disk answers. The one that waited longest comes first. Eight such files leave no place for the others, until one is watched no more.
  A screen has at most 12 looks and reads on their way to a disk, those of files watched no more included, so it never takes all 16 threads that fdash has for the files of a root.
- **It ends with the call.** `RunningCall` closes the link when the plugin ends its screen or its process ends, and what still looks, reads or waits stops with it.
- **Limits.** 32 watched files (`SCREEN_LIMITS.watchedFiles`), 8 `files.stat`, `files.readFile` and `files.readText` at once for a screen; a further one waits 10 seconds and then fails.
- **A text** (`textView`) is read by the page too, through the addresses for the file viewer with `plugin=<id>`, so the core asks for the plugin and the user at each part. See [Texts](#texts).
- **Elements need nothing of their own.** One that shows a file names its path with size and time, and the page reads it at the signed addresses it has already.

### The screen of a viewer

A viewer of the manifest names a `page` or a `screen` (HTTP API 7.0). A tab of the kind `viewer` shows either, and nothing asks which viewer it is
(`tooling/architecture/src/builtin-names.test.ts` finds the id of a built-in plugin in a source of the apps, the packages or the core).

- **One place says which screen a tab has:** web-core `tab-kinds/tab-screen.ts` (`tabScreen`, `screenOpening`), for viewers and for pages in tabs. `OpenScreens`,
  windows, luggage and the drawing (`apps/web/src/tab-kinds/screen-view.tsx`) ask only it.
- **The opening names the file by its path alone.** The core asks `AccessPolicy`, looks at the file and gives the plugin its size and time, so the first drawing needs
  no question of the plugin. A file that is missing or cannot be reached opens the screen too, with its
  `problem`; what may not be read, or is a folder, is refused, which ends the screen with the reason and "Retry". A command that opens a viewer's screen is refused in the manifest.
- **Files around it.** The opening has them when the list is loaded, so that the first drawing knows whether there is a next file. The screen asks once with the call
  `around`; from then on each change of the list is told by the message `around`: 50 files on both sides, the first, the last, the place and the number of all (web-core `filesAround`, `apps/web` `use-files-around.ts`). It is the list that pages ask for with `viewer.neighbours`,
  and only the screens in sight are told.
- **A step is the plugin's.** The SDK (`screen/viewed-file.ts`) opens the file and says `showing`; the app then renames the tab, moves the cursor of the list and forgets
  the saved state. `around()` counts from the asked file at once, so that quick presses add up; a message about another file than the asked one is dropped.
  The SDK keeps no queue of wanted steps: an author asks for a file, not for "one further", so a wish beyond the known files could not be told. 50 on each side are about
  9 KB for a step with names like `IMG_1234.jpg`, and more than anybody presses while one file opens.
- **A file that cannot be opened is a step too.** `show` answers it with its `problem`, as the image viewer shows the error of a missing picture: else one deleted file
  would block the way. A file of another folder is refused by the SDK before anything is shown, and by the app again.
- **A held key** counts once unless `repeats` stands at the button, at the shortcut of the screen or at the field with `submits`. Then the app sends the message with `held`, once the plugin has answered
  everything, and the SDK leaves it out while the handler still works: a held PageDown goes from file to file as each one opens, and never on after the key is up. The drawing passes over
  `repeats` at a button with `confirm` or `danger`, whoever sent it; the core does not look at it. One place decides: `press` in `ui/screens/screen-drawing.tsx`, by web-core `repeatsHeld`. The key must have been pressed
  first for the same thing in this screen (`use-held-key.ts`): the Enter that opened a viewer from the list repeats nothing in it.
- **Enter in a field** is the field's unless it has a modifier and the screen has a shortcut with it where the user is (web-core `shortcutOfEnter`). The field asks before it does
  anything itself and `ui/screens/screen-drawing.tsx` does what the shortcut says, so the dialogs of `ui-kit`, which have a rule of their own for Enter, never see it.
- **`reads`** says what the plugin will want of the file. Nothing depends on it, so a wrong one costs nothing; it is there for a page that reads ahead.
- **Tab** leaves the screen of a viewer for the other panel, as in every viewer, but not a dialog or a row with a field.
- **Opened by the name of the file alone** ([Plugin pages](plugin-pages.md)) the session starts at once, but nothing of it is drawn until the content is known. Calls that
  change something wait until then (`WAITS` in web-core `screen-host.ts`, as `heldCalls` for pages) and are refused when another viewer gets the tab. Two viewers with the
  same screen keep the session, and `switchViewer` keeps the saved state with it. What the plugin's server code stores by itself cannot wait; the guide says so.
- **While it cannot answer** the last drawing stays, buttons say `aria-disabled` and shortcuts do nothing. Words come only after a second (`useHasLasted`), so a quick
  start does not flash.

## Elements and updates

A screen is a **flat list of elements**. One that holds others names them by id, and `root` holds all. An update carries the elements
that changed, whole, the ids that went, and rows. Nothing says how something looks: the plugin gives a tone, a main button, a wide
column; colours, sizes and distances are fdash's.

**What things mean** are three words: `tone`, `strong` and `announce`. API 0.7.0 had one field for them, `style` of a text. `textMeaning` (web-core) is the one place that knows both
(`decisions/texts.json`); the old words go with the next line of the API. A tone is always a colour, a sign and a word for screen readers together: `Tone` of ui-kit
carries the word, so no component can draw a sign without it (`useTones` in apps/web).

An element fdash does not know is drawn as nothing, so a new one does not break an older drawing; a plugin that needs it asks for the
version of the plugin API that has it.

**Rows of tables** are not in the element, which has only `rowCount`. The user interface asks for a window (`rows`, at most 400) around what is
visible, and the plugin sends the rows that changed in it. So a table with 10,000 rows costs what 400 cost.

**What a plugin wants of fdash** comes with an update as `calls` (start a task, choose files, show a file, save the state, put the focus into a field, close), and its answer is the
message `answer`. What server code has anyway (`kv`, `settings`, `fetch`) it calls itself.

### Texts

The element `textView` shows a file or a text of the plugin, by the logic of the [text viewer](text-viewer.md) (`viewer/element.rs`), one module for each view. It says what it is of (`source`), its options, and the number of its **view**.

- **A view is known by a number**, not by its element: its news and what is done with it stay when the element moves, vanishes and comes back. An SDK gives the numbers in the order in which the views are drawn first.
- **Where the user is in a text** belongs to the file and to the id of the element (its place in the drawing, or its key), as numbers count on with every step of a viewer. The tab keeps it (`text-places.ts` of web-core, at most 20), a
  viewer's as a page's; a text of the plugin's own in a viewer belongs to the shown file. Such a text has no name, so what is kept goes to the first view that an element shows
  after the screen was opened or the viewer went to another file, and a later view there begins at the beginning (`shown-views.ts` of apps/web). A running text takes its place along to another element. The page keeps a place for the text that says it, never for what the element shows by then: a text tells its last place as it leaves the screen.
- **News** (message `textView`): place, line, selection, search, counting of lines, size and encoding (`hasChosenEncoding` when the user or the plugin chose it), once something of the text is seen, and why nothing more is read. `ScreenTexts` of web-core sends the latest only, and not before the plugin
  answered those before (`Latest`). A place is told once the text stands still.
- **Acts** (call `textView`): find, go, select. The options of the update hold before them: the page tells them to the module as it hands over the act (`use-screen-text.ts`), not once React has drawn them. One that comes before the text is drawn waits in `ScreenTexts`, as the module loads with the first text. Only `goToLine` answers late: where it came to, `CANCELLED` when the user or the plugin went elsewhere first or the view left the screen, or `IO_ERROR`.
- **A step of a viewer** to another file ends what the SDK still waits for in the views before (`overtake` in TypeScript, `leave_texts` in Rust), as an overtaken read. The page joins a text to its view only while both the view and the file are those of the element, so a new number at the same element begins empty.
- **Acts as data** (`act` of a button and of a text field): the page does it, and the plugin hears nothing. `ScreenSession.actInText` sends what is typed and waits for the answer to the last message of the
  user (not to news), so a search is for the text that was typed. After a step of a viewer nothing is done that was meant for the file before, by the `seen` that `act` has too. While the plugin is away it is done at once, or not at all when something typed was not answered.
- **A text to edit** (element `textEdit`) has a number among the views, and the same call and message: its acts are those of a view and `save`, `undo`, `redo`, `toUtf8`; its message has `edit` in the place of `news`, with facts and never the text. fdash keeps and saves it ([Changed files](changed-files.md)) and
  draws the line above it. While it is only read (`readOnly`, too large) the element is drawn as a `textView`.
- **A button that carries `save`, `undo`, `redo` or `toUtf8`** is disabled by the page while it would do nothing (`text-acts.ts` of web-core, `ShownTexts.useful`). The plugin would know it a round trip later, and the keys pressed right after a letter would meet a button that is still off.
- **Where the user is** (element `textPlace`) names a view and says nothing else: the page fills it from the text that is drawn (`ShownTexts` of apps/web), so it runs along with the scrolling and stands anywhere, also twice.
- **Nothing of it waits for the plugin.** Scrolling, selecting, searching on and following are done by the page, so nothing is dimmed when the plugin is busy or gone; only the news wait.
- **Follow** is the viewer's: the page asks for more once a second while the end is seen. The core watches no file for it.
- `closed: true` of a source says that the plugin closed the file: the page keeps what it has and reads nothing more.

### Shortcuts

The manifest names the shortcuts of a screen with their first keys (`contributes.screens[].shortcuts`, contracts `plugins/shortcuts.ts`; those of viewers and
pages are the same, [Plugin pages](plugin-pages.md)), and the list of plugins carries them to the user
interface. There they are entries of the one keymap (web-core `keymap/plugin-shortcuts.ts`, id `shortcut.<screen id>.<name>`), so the page of the settings, the values for the phone and
what the user stored (`keymap`) are those of fdash's commands. They hold only in their screen: they take no key from a command elsewhere, and a conflict is only one among those of the same
screen. The settings say which command is covered there. `useKeymap` joins both, and the drawing gets the result with the other things of the window (`ScreensView`).

A press goes: the part with the focus (a table, a menu, a field that types) → `shortcutOf` finds the name by the keymap (contracts `pressedShortcuts`, the rule that pages in a frame use, too), the first one that is there to use → `shortcutAct` says what the name does now: press an element, change a
check box, go into a text field, a select or a filter (`ScreenSession.goTo`, in the user interface alone, so also while the plugin is away; `FittedMenu` puts the focus on its dots for one behind them), open the page of a link, tell the plugin (message `shortcut`, only for the names that `root` lists), or nothing. The plugin never sees a key. A name of the manifest keeps its keys from fdash also while it does
nothing. `KEPT_CHORDS` are refused in the manifest and in the settings, and left out when they are stored.

What is in front is said in one place, web-core `frontOf`: the open dialog, else the details over the screen, else the screen. Shortcuts, Enter in a field, the main button and the digits of cards choose only there. What is not drawn, in a folded section or in details that are left out, is passed over (but a folded section opens for the shortcut of a text field in it); what is covered does nothing: a name
whose element is covered keeps its keys (but for an Enter in a field, which is the field's then), and an Enter goes no further than a main button that is covered. What the plugin does itself goes on under
details, not under a dialog. `user-interface/in-front.json` and `covered-shortcuts.json` have the cases.

A key that led into a field and is held still types nothing there (`HeldKey.isForShortcut`).

A shortcut of the plugin that is pressed while its screen is not drawn yet waits and is done after the first drawing (`useEarlyKey`), so who opens a file and presses Ctrl+F at once is in the search. The last such press counts (`waitingAfter`). Any
other key takes it back, but for text, Enter and Backspace after a shortcut with Ctrl or the like: that is meant for the field that this one opens, so it neither
takes it back nor counts as a shortcut itself; that text is not kept. It is forgotten as well after a press with the pointer, after 5
seconds (`EARLY_KEY_MS`), when the browser's tab is hidden, when the user goes elsewhere and when the screen cannot open, and it never
presses what has the style `danger`. The keys that leave a tab (`keysOfWaitingTab`: Escape, F3 of a viewer, Alt+W) stay fdash's until the
screen is drawn, so one that does not come can be closed.

The call `focus` finds a field or a text by the `key` of its author (`focus.ts`; an SDK that waits for `open` holds it until the first drawing), after the update it came with. Each field asks `askedFocus` after it is drawn, which says yes once;
what the user does before that ends the wish, and so does a drawing without the field. Who went into a text field after the last step they took elsewhere, or typed in one, keeps the focus,
unless the call comes with the first answer to what was typed.

This is the one way to the focus.

A drawing that disables or removes the element with the focus leaves it to nobody, and keys go to fdash then. `useKeptFocus` puts it on the dialog it was in, else on the place around the
screen, after a closed dialog had its turn to give it back. `aria-keyshortcuts` everywhere comes from `ariaKeys` of ui-kit.

## State and what is remembered

A `State` lives in the SDK alone: `bind` is `value` and a handler that writes the state (`state.ts`), so nothing beyond the SDK knows of it (ADR-0060, 10 and 11).

- `KeptStates` holds the states of `savedState` and of `remembered`: gives them what was kept, name by name, when it is alike to what they begin with, and finds what changed as JSON text.
  JSON has one empty value: an emptied state is kept as `null` and comes back as `undefined`, or as `null` when it begins with that. What JSON would lose (a `Set`) is an error.
- A kept value never keeps a bound element from being drawn: when `bind` finds that the element cannot show it, the state is at its beginning meanwhile (`putRight`) and the view runs once more, at most. fdash is told the kept value all the same until somebody calls `set`, so a choice that comes late is taken again and nothing is lost that the user did not change.
- **`savedState`** goes whole as the call `saveState` and stays with the tab. **`remembered`** goes as the call `remember` with the changed values and all `names` the screen has, in the same update as the answer to what
  the user did: a tab that closes waits for that answer and for nothing more.
- `RememberedValues` (web-core) gathers these for half a second, writes them with `rememberOnScreen`, and answers the call when the core has them or refuses them; a refusal is said to the user, as "too large" of the SDK is, until the core has taken a later change. It writes at once when the tab closes, moves to another window or is
  opened anew (the new screen waits for that write for at most 2 seconds, so that it begins with it), and with a request that outlives the page when that goes. What comes after that (`end`) is not gathered any more. A core that is not reached is asked again. A known limit: a page that is loaded again
  before the plugin has answered the change does not remember it.
- The core merges by name in one step (`PATCH .../remembered`), so with two windows the last change of each value wins, and drops what is not among `names`, so that values of an older version take no room for good. It gives them to the plugin in `opening.remembered`. What a page writes there itself is dropped.
- "Reset the view" (`tab.resetScreen`) forgets them for this kind of device, puts moved borders back and opens the screen again with its `savedState`. The page of the plugin in the settings forgets them
  for all its screens on every device (`listRemembered`, `forgetRemembered`); a screen that is open shows that when it is opened next.
- "Begin anew" on the page with an error is there when the screen has a `savedState` or remembers something for this kind of device, and forgets both. When they cannot be forgotten, the user is told.

## Rules every user interface keeps

These are in the shared cases. Reading them is the quickest way to begin another drawing.

- **The user owns what they typed** until the plugin has answered it. One change of a field is on the way at a time; meanwhile the newest
  is kept back, and it goes out before a press does. An answer with `refused` leaves the text and shows the error.
- **What was typed belongs to the record it was typed for, and no field refuses a letter.** The author gives details a `key`, which the SDK puts into the ids of
  their parts, so fields of another record are other elements. The user interface sends what it holds back before it tells of a cursor, a selection or
  a press. What is typed into the details while such a step has no answer waits as an edit, with all that the user does after it, and is done to
  the same field of the record that the answer shows. The whole rule, with who tells what is lost and what happens when a session, a tab or the
  page ends, is [Who owns a typed text](described-screens-notation.md#who-owns-a-typed-text). `tooling/screen-preview/src/typed-for-one-record.test.ts` checks it with
  random steps, `typed-over-a-step.test.ts` with a viewer whose updates arrive when the test says so, and `typing-on-a-slow-line.test.ts` beside it at the speed of people over a line of up to a second.
- **While the plugin is away, nothing of a drawn screen is dimmed, moved or taken away** (`ScreenPhase` `opening` and `ended`, or no connection), also after the last attempt. Buttons and shortcuts
  that need the plugin rest and look as always (`Button` `resting`). What the user interface does itself goes on in the session before (`ScreenClient.typing`): fields, folding, closing (`hide`). After a second words lie over the
  end of the drawing and in an open dialog, which covers it; after the last attempt they stay below it, with "Retry" and "Begin anew". Only a screen that was never drawn, or that fdash could not draw, has the reason in its place.
- **A dialog, and details that cover the list, close at once** when the user says so, whatever the plugin does (`closed-parts.ts`): the next key or tap is for
  what shows then, not lost while the plugin answers. Details show again for another record, or after a later press that keeps them open. A dialog stays closed while its `onClose` is at work (`busy`), names its plugin, and gets no focus on its main button when no
  press led to it (`view.unasked`).
- **Each element stands in one place.** A description with an element in itself, or in two places, ends the screen (`structure.ts`), and so does an
  error while drawing (`ScreenBoundary`). The rest of fdash goes on, and so it does after the page is loaded again.
- **Lengths are checked before sending.** A text that is too long stays in its field with the reason. When the core refuses a message all the same, only
  that one is given up, and what was typed is told as lost; only `NOT_FOUND` means that the session is gone.
- **An update has a limit** (`SCREEN_LIMITS.updateBytes`). The SDK measures before it sends (`told-screen.ts`): a drawing that is too large leaves the one
  before with the reason above it, a call that is too large fails in its handler, and the log says how much it was. The core ends the screen of a plugin
  made without the SDK that sends more (`details.tooMany`), logs it, and the user reads why the screen was opened again.
- **Whoever lost something asks for all of it** (`repeat`), after each reconnect too. The SDK sends every call without an answer again with it, and the user
  interface passes over numbers of calls it knows.
- **`seen` and `n`.** What the user does names the version of the drawing they saw. The plugin drops what was meant for another element,
  and says so. When a viewer goes to another file its elements stay the same ones, so the SDK keeps the number of the first drawing after the step. The one rule for a lower `seen`:
  what the user did to something of the file before is refused in the same way (`change`, `submit`, `edit`, `paste`, `select`, an `open` of a card, and a press of a button that has `confirm` or `danger` now or had it since `seen`), and what only steps or
  belongs to the user counts (any other press, and what is bound to a remembered state), as who steps fast presses before they see the next file. The user interface knows the step by the call `showing`
  (`shown-file.ts`): it ends an open question then, drops and tells a refused or unsendable text that still stands in a field, says Enter with the `seen` of the text before it, and after a crash of the plugin it tells what was typed for the file before, where it puts back what was typed for this one.
  A border that keys moved in the file before goes back untold when the plugin crashes after the step and before it heard of the move, also one of a remembered state: the user interface does not know which borders are the user's.
  The SDK ends at the step what was refused or failed at elements; a reason that the user had not seen yet, by the highest `seen` of what they did, or that comes later stands above the screen.
- **An update never moves** the cursor, the scroll position or the focus; only the call `focus` does the last. The cursor of a table follows the key of its row. `table.cursor` counts
  only when it becomes another one. When its row goes and another one comes under the cursor, the plugin hears of that one.
- **One main button at a time**: that of the open dialog, else of the details, else of the bars at the end of the screen, else of the rest (`frontOf`, so one that shows). Others with
  `style: "primary"` are drawn as usual ones.
- **An author may arrange the screen** (ADR-0060): `row`, `column`, `bar`, `line`, `panel`, `details`, `spacer`, `splitter`, `byRoom`. `standing.ts` is the one function that decides by the
  room: it takes the description and the width in units and answers the parts that stand, with their widths. In a row without room those with `littleRoom: "hide"` go,
  then the details cover the screen, then the row is a column. A part needs 12 units, a `byRoom` takes `wide` from 24. Only rows and dialogs narrow the width, so
  it is a question of the description and the tab alone, and a drawing measures nothing for it. A dialog, wherever it is written, and details that cover the screen are lifted out of their part
  and become the last children of the screen, dialogs after details. `decisions/standing.json` has the cases.
- **What may stand where** is said in `screen-holders.ts` of the contracts: a `line`, a `bar` and a `menu` take the parts listed there, all others take any but a `separator`. The types of the SDK for TypeScript come from the lists,
  a test compares those of the SDK for Rust with them, and `screen-drawing.test.tsx` draws every part in every place.
- **Only a border with a `splitter` moves**, and one side owns its size. fdash keeps one number for it as long as the tab is open (`OpenScreens.bordersOf`, by the tab and `drawnName`; it goes along to another window): what the part before it has of
  the two beside it, in percent. With a `value`, the same number, the plugin hears of a new one once at the end (`change`, as of a field), fdash keeps nothing, and the border stays where the user left it until the plugin has answered (`UntilAnswered`). A double click sends its `beginning`, which the SDKs take from the bound state, as a `change` too. Keys end 400 ms after the last press, or before the plugin hears of anything else that the user does and as the tab goes (`ScreenSession.moveBorder`), as what comes next may take the border away. `movable-borders.ts` has
  the maths for both directions: parts joined by moved borders divide the room they had together, all others keep theirs. A splitter counts only between the two parts it was described between, so a kept
  number is never used for others. Across, the room is known from the tab; down, a drawing has to say how much height the parts share (web: `useSharedHeight`).
- **A `menu` hides, a `bar` only arranges.** `menu` holds actions and measures the room it has: `fitting` decides which of them show by `show` ("always", "never", or while there is room), the rest goes behind one "…" at its end, which
  gets the focus when what had it goes there (`useBarFocus`). It is an element of its own, so it stands in a header, a bar, a line (`small-line.tsx`, its controls as low as those of a header) or alone. A bar measures nothing: texts give way first, down to about 8 letters and a title to 12 (`--fd-bar-title-least`), then menus, then fields, then it wraps
  (`control-bar.tsx` of ui-kit). A menu is as wide as what is seen of it, so the room of what it hides goes to the title and the spacer. To learn what it could have, `useFitting` marks the bar for a moment, in which all its menus take what they may;
  the answer goes by the bar alone and is drawn before the next frame, so no width has two answers and nothing flickers. An `icon` is a word of a fixed list in the contract (`ScreenIconSchema`), alone in a menu and at the title of details or a section, before the label elsewhere; the drawing picks the sign, so another user interface has its own.
  When a row or details stand otherwise, `standing` answers another `arrangement`, and `FocusKeeper` puts the focus back where it was.
- **What is only unwise is advised, what is unsafe or cannot be drawn is refused.** A part that works but is better otherwise says so to the drawing (`advise`), and the session writes it into the log once for each part: units that are no halves are rounded, a filter with many choices is drawn.
- **The header is the plugin's.** `screen.header` names a `bar` that is no child of the screen; `arranged` hands it to the frame of the tab, which draws it as any bar, only that it never wraps. Without one, or with an empty one, there is no
  header and no default for it: what a plugin does not write is not there. A [window of its own](detached-windows.md) keeps its strip. The description is plain data and not tied to screens, so that a plugin's page in a frame can hand over
  the same one later; that is not built, and until then fdash writes the name above such a page.
- **An element may be in both branches of a `byRoom`** with the same id; only the branch in use stands. A drawing keeps the focus, the text and the caret when the branch changes
  (web: `FocusKeeper`). The browser's own undo of a field begins anew there. A known limit: where the window itself goes from two panels to one, the whole layout is another one, and the focus and the caret are lost;
  what was typed stays.
- **Details in a row that lacks room cover the whole screen**, however deep the row is, and what they cover is out of reach.
- **Bars and grids come from the order**: buttons that follow each other are a bar, fields that follow each other a grid (`blocksOf`). This is a rule for loose parts; who wants it otherwise writes a `bar`, a `line` or a `row`.
- **What keys do** is `tableStep`, `shortcutOf` with `shortcutAct`, `frontOf` and `buttonOfEnter`; a key for a row that is not known, as it is scrolled far away, shows it first (`show`), and the next press acts; clicks are `rowClick`: where rows are selected as in a file list
  a plain click selects its row and nothing else, whatever the device setting "Mouse selection" says, and a tap leaves what was ticked. A drawing asks and does what the answer says. In a table `TableHands` does it: where a range begins, which cell is edited, paste and
  fill. An edited cell stays with its row, by the row's key.
- **Escape** goes to the innermost: an open editor, a selection of rows, the dialog, the panel (`panelInFront`), then the details that cover the list. Held on, it closes nothing else. The details take
  the focus when they cover the list and give it back. The browser's Back, a phone's own, does the same as their button (`DetailsPane`, `takesBack`).
- **The width that decides is the tab's**, not the window's, in rem, and only `room.ts` decides by it: from 64 a section with
  `collapsed: "auto"` begins open, below 34 columns go to a second line. Whether details stand beside the rest is a question of units (`standing.ts`). `tableRoom` (`table-room.ts`) gives each column a least width by
  its kind and says which go when these do not fit, in any width: those marked `hide`, those marked `below`, then the others, of each the last one
  first; the first column stays. Before that a drawing cuts texts, and only when something is missing: a column is never cut while another has room to spare. What all of them show is counted in letters, a sign included
  (ui-kit `recordTemplate`); what is missing comes from the columns that share the room, down to their least widths, then from the `fit` ones. `decisions/columns.json` has the cases. An author writes no condition on the width, only the two branches of a `byRoom`.
- **Pictures** are names: a file in the plugin's `assets/`, or a `data:` URL that a task stored in `kv`, of pixels only and never SVG (`stored-picture.ts`). They are never recoloured; `dark` names another
  file for the dark theme. The room for one is kept while it loads.

A heading that stays at the top while its group scrolls is a **nicety of a user interface**, not a promise: GPUI's list cannot do it. In the same way a
heading is as high as the other rows, because lists with one height for all are the fast ones.

## Shared cases

| Folder in `packages/contracts/screens/` | What it proves                                                                                                                                                                   | Run by                                                    |
| --------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------- |
| `sessions/`                             | An SDK: the sample screens (`plugin-sdk/src/screen/samples/`) answer these messages with exactly these updates                                                                   | `samples.test.ts`; in Rust `src/screen/tests/sessions.rs` |
| `user-interface/`                       | An interpreter: after these updates and this input it says these messages and shows these values, cursors and buttons                                                            | `tooling/architecture/src/screen-vectors.test.ts`         |
| `decisions/`                            | Questions with one answer: what a text says, keys in a table, clicks, shortcuts, what is pasted, which buttons fit, how a row with its splitters and a `byRoom` stand in a width | The same                                                  |

`sessions/` are also ready screens to draw: every update in them is a real one. After a change on purpose `vitest -u` writes them
again; read the difference, as it is what plugins will see.

The widths in `user-interface/` are in rem, with a unit of 1.375 rem (the one for a mouse): the test lets the screen stand in the width (`standing`) and asks then what is in front, as the drawing does.

## The SDK in Rust

`packages/fdash-plugin-sdk/src/screen/` is written after the one in TypeScript and passes the same sessions; its ids of elements are others, so the test finds
for each shared id the one that always belongs to it.

- `session/` runs the author's code without a clock and without a process: whoever drives it hands on messages, polls the work and says how much time has passed. `run.rs` does it in a
  component, where waiting for messages is the only way to let time pass; `testing/` does it in a test.
- `drawing/` holds one description and compares two; `ui/` is what an author writes with, `table/` the rows in windows, their order and their messages.
- An element's id is the line and column that wrote it with eight digits for the file, and a count for each time the same line wrote one into the same container
  (`l12c9f3a07b1c2#2`), or its key.
- `saved_state` and `remember` answer a value of the author, whose fields are what is kept (`session/kept.rs`), compared as JSON with numbers as JavaScript writes them. A `State` that was read from what was kept
  knows its beginning (`kept_json.rs` marks each place in the beginning where one stands, `placed.rs` says while serde reads which place it is in) and is written as the kept value while an element cannot show that one, by the same rule as in TypeScript.
- `text_view.rs` is a view of a text; what is done with it is a value (`TextAct`, `LineAct`) that a handler answers or work waits for. It waits in the view until a drawing shows it (`Session::act_in_views`).
- `session/open_files.rs` hears of changed files as `open-files.ts` does. Its questions to the host go on beside the handlers (`Shared::begun`, polled in the order in which they
  began), and only `on_change` and `close` bring them into a plugin. The files of a test are in `testing/files.rs`.
- The screen of a viewer: `session/viewed.rs` opens the files and steps, `session/around.rs` counts from the asked one, as `viewed-file.ts` does. The opening is
  read only when the plugin asks for `cx.viewer()` (`OfViewer`), so other screens hold nothing of it. `cx.saved_state()` keeps hold of
  the States it gave (`Kept::gives`), and a step puts them back to their beginnings by their places in the JSON (`Beginnings::begin_as`). What is no State is out of reach, so such a screen fails as it opens
  (`Beginnings::plain`). Right after a step `AnyCx::after_step` looks whether the screen saves the beginning, before the plugin changes anything. The list of a test is in `testing/viewer_list.rs`.
- Only thin shells know the type of a screen or a row (`erased.rs`, `work.rs`, `SpotOf`, `PartsOf`): what is behind them works with `dyn Any` and is in a plugin once, whatever
  its number of screens. What is added to `ui/` or `table/` keeps to that. Lists by name are `ByName`, one map for all of them; objects are made with `wire::object`; text of a value with
  `wire::json_text`, as `to_string` brings the writer of indented JSON along.
- The host is a type and not a trait (`host.rs`), so a plugin holds only the functions of fdash that it calls. In tests it is `testing::host::Host`.
- The order of rows (`table/compare.rs`, `sorted.rs`) is kept in keys whose bytes compare as the values do, about one byte for a letter.

| Component, bytes (2026-12-28)            | No screen | "Greeting" | "Contacts" (a table) | Both    |
| ---------------------------------------- | --------- | ---------- | -------------------- | ------- |
| `opt-level = 3` before that              | 82,512    | 560,578    | 812,147              | 915,638 |
| `opt-level = 3`                          | 82,512    | 403,194    | 571,503              | 585,609 |
| `opt-level = "s"` for all but the plugin | 79,341    | 302,526    | 430,936              | 443,166 |

A screen that listens to a file adds about 55 KB to "Greeting" (365,984), one that is a viewer about 105 KB (415,936).

In Node on Windows, medians, before that at `opt-level = 3` and after it with `"s"`: the first compile of "Greeting" 187 and 81 ms, from the start of its process to its first
content 12 ms both times. A table with 100,000 sorted rows: the first sort 87 and 64 ms, a move of the cursor 36 and 28 ms, an edited cell 35 and 27 ms, heap 40.5 and 23.6 MB, of which 18.9 MB
are the plugin's own rows. With 10,000 rows in groups: heap 2.6 and 2.3 MB, of which 1.9 MB are the plugin's own (TypeScript: 4.1 MB).

## The drawing in the web app

- `features/screens/` connects: `OpenScreens` keeps a `ScreenClient` for each tab, `tab-screen-host.ts` does what a plugin asks for.
- `ui/screens/screen-drawing.tsx` draws the blocks, one file for each kind of part. A component gets the element and calls
  `session()`; it holds no state of the screen. `use-table-hands.ts` is all that ties a table to web-core.
- Bars and grids get their React keys from `BlockKeys`, so a field that appears does not take the focus from the one after it.
- `ui-kit` got `RecordTable`, `CardList`, `DetailsPane`, `Notice`, `ControlBar`, `FittedMenu`, `SmallLine`, `ClosablePanel`, `Picture`, which know nothing of plugins.

`tooling/sample-screens` is a plugin with these screens and a larger one, "Library", which has every element; "Backup" ends in a plan and a job. Use it to look at a change.

## What a drawing in GPUI has to do

Compared with the element list of the prototype (branch `proto/gpui-desktop`, `docs/progress/gpui-elements.md`): all elements exist there or are moderate work.

1. Port `packages/web-core/src/screens/` (about 2,300 lines) and pass `user-interface/` and `decisions/`.
2. Give each control the id of its element and each row its key.
3. Write a value into an input only when `ScreenSession` says so, or the input loses its undo history.
4. Take text widths for `fitting` from the framework; which buttons go is decided there.

## Measurements

2026-12-26, a debug build of the core with the sample plugin, headless Chromium at 2400x900, median and longest of ten:

| What                                                | Median | Longest |
| --------------------------------------------------- | ------ | ------- |
| "Greeting" opened to its first content              | 58 ms  | 67 ms   |
| "Library" with 10,000 rows opened to its first rows | 85 ms  | 91 ms   |
| Cursor down to the details of the next row          | 32 ms  | 45 ms   |
| A cell edited to the count that the plugin changes  | 33 ms  | 40 ms   |
| Ctrl+End to the last of 10,000 rows                 | 43 ms  | 49 ms   |
| A letter in the filter to the rows left of 10,000   | 49 ms  | 54 ms   |

The SDK alone, with 100,000 rows sorted by a column (Node on the same machine): the first sort 426 ms, then 27 to 42 ms for a move of the cursor and 22 to 26 ms for
an edited cell, as `SortedRows` keeps the order and puts back only the rows whose value changed. Sorting anew took about 450 ms each time.

With other builds running on the machine the same took up to twice as long. The plugin's process was running already.

Memory of one session in the plugin's process (the sample plugin, 2026-12-26): 4.1 MB of heap with 10,000 rows, 42 MB with 100,000, of which about 36 MB are the
plugin's own rows and about 6 MB what the SDK keeps for each line. With 100,000 rows five reloads within some seconds still end the process.
Several open sessions add up: each keeps its rows and its drawing until it is closed (decision 2026-12-28).

## Known next steps

Both make a session with many rows smaller; neither is built.

- **Rows that a plugin only reads are shared** by the sessions of its process, instead of being kept once for each.
- **Lines are computed only for the visible window.** The SDK makes an object with its keys for each row of a list now, also with groups; it could find a
  line by its number and keep only those that are sent.

## Not there, on purpose

- **Possible later**, each a new optional field or element: tabs, several values in one select, dates, a tree that loads its branches, rows
  moved by dragging, a chart, a question asked inside a handler (`await confirm(...)`), groups of the operations in a plan's preview
  (`plan.groups`), files besides folders in `chooseFiles` (fdash has only a chooser of folders).
- **Not planned**: colours, sizes, HTML, positions, a condition on the width or the device (but `byRoom`). What needs them is a page.
- Two user interfaces with one session at the same time. Each window opens its own; when a tab moves to another window, its session goes there
  ([detached windows](detached-windows.md)).
