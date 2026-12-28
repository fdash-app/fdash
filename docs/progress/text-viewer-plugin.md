# The text viewer as a plugin in Rust

Step 10 of the [plan](viewers-as-plugins-plan.md) ([ADR-0060](../adr/0060-viewers-are-plugins-composed-of-elements.md)). Built on 2026-12-28 on the branch `feat/text-viewer-plugin`: `plugins/text-viewer/src/viewer.rs`,
about 300 lines. The owner has tried it on 2026-12-28 and finds it good and fast enough. What fdash had for the viewer before it is gone (section 7).

**In short:** it does what the viewer before it does, with a few differences the user can notice (sections 3 and 4): Wrap and Numbers do not change in viewers that are open already, a press of Find, Line…, Wrap, Numbers or
Follow takes one round trip longer, the bar on a phone is tidier, and these buttons rest while the plugin or the connection is away. The line runs along while one scrolls and the next match comes at once, as before: fdash
does both itself.

## 1. What the viewer before it does, and who does it now

"Element" is `text_view`, drawn by the app. "Plugin" is the screen below. "App" is the frame around every screen.

| Before                                                                                        | Now                                                                                                                                             |
| --------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| Arrows, Page Up and Down, Space, Home, End, Ctrl+A, Ctrl+C in the text                        | Element, without a round trip                                                                                                                   |
| Large files: only a part is loaded, own bars for the place in the file and across             | Element, the same code                                                                                                                          |
| The bar says size, encoding, percent, line at the top; also how far lines are counted         | Size and encoding: plugin from `text`. Percent and line: `text_place`, drawn by the app beside the view, runs along while one scrolls.          |
| Find: Ctrl+F, Enter, Shift+Enter, Match case (Alt+C), "3 of 35", marks, Stop, Escape          | Row and words: plugin. Search, marks and count: element. Next, previous and Stop: acts of the element at the plugin's buttons, done by the app. |
| A small file is searched while one types, a large one on Enter ("Press Enter to search")      | Element decides, as it knows the size, and `view.search()` says that it waits.                                                                  |
| Closing Find selects the match, so that it can be copied                                      | Element, when its search becomes empty.                                                                                                         |
| Go to line: Ctrl+G, "The file has 150,000 lines.", progress, Stop; the row closes on arrival  | Row: plugin. Counting: element.                                                                                                                 |
| Wrap (Alt+Z) and Numbers (Alt+N) are settings of the plugin and change in every open viewer   | `remembered`: kept for each user, computers and phones apart (owner, 2026-12-28). Another open viewer does not hear                             |
| Follow (Alt+O): stays at the end, pauses when scrolled up, "The file was started anew."       | Switch: plugin. Following and what is said: element and app                                                                                     |
| Notes: binary file, Windows-1252, broken bytes                                                | Plugin, from the text.                                                                                                                          |
| "The file has changed.", "could not be read", with Retry                                      | App, a line above the text                                                                                                                      |
| More than 2 MiB is not copied, and that is said                                               | App, as only it knows of the copy                                                                                                               |
| The place comes back after a reload and in another window                                     | Element (`view` keeps it with the tab)                                                                                                          |
| Find, its text and the selection stay while the user is in other tabs, for four texts at most | Find: plugin, in every tab and after a reload too (`saved_state`). Selection: element, as today                                                 |
| Focus: the text has it at once; Tab goes to the other panel; a row gives it back              | Element and app, as before.                                                                                                                     |
| A phone: larger targets, 16 px in fields, digits first on the keyboard, a bar for the finger  | App and element; digits by the number field                                                                                                     |
| Open with, F3, Escape, the header, a window of its own, the name of the tab                   | App, as built in step 8                                                                                                                         |
| Content is shown as characters only, never as markup                                          | Element, the same code                                                                                                                          |

Previous and next file are not in it: today's text viewer has none, and Page Down belongs to the text. `viewer.show` stays ready for it.

## 2. What building it showed

The screen reads well: one line for each option, the shortcuts at their buttons, and nothing says how a text is loaded, searched or followed. An act of the text is handed over as data, `.does(self.view.find_next())` at a
button and at a field, and fdash does it without asking the plugin.

Found and mended on the way, for every plugin:

| What was wrong                                                                                                       | Now                                                                                                                        |
| -------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------- |
| `focus` never found a text by its key in the app, though the harness of both SDKs said it did                        | It does (`focus.ts`)                                                                                                       |
| With the focus on a button of the bar, End, Page Down and the arrows did nothing                                     | They go to the one text that fills the screen (`text-keys.ts`)                                                             |
| "Match case" after a search in a large file waited for Enter                                                         | It searches again at once (`viewer/element.rs`). What was only typed still waits                                           |
| The numbers beside the lines began again at 1 after the first block of a large text, in the viewer before it as well | They are right (`text-lines.ts`), and a test compares the picture                                                          |
| The place in a text was not kept in the tab of a viewer                                                              | It is, with the tab (`ViewerData.texts`)                                                                                   |
| The app read the file only when the plugin had answered                                                              | It opens the text at the tap for a viewer with `"reads": "text"`, and the element takes that text up (`use-text-ahead.ts`) |

Still missing for an author:

| What                                                                                       | What this plugin does instead                                                                     |
| ------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------- |
| No plugin can write "3.9 MiB" or "150,000" as fdash does, by the language and the settings | It writes both in English itself (`words.rs`)                                                     |
| A checkbox has no longer name beside its label                                             | "Wrap" and "Numbers" are also what a screen reader says; they were "Word wrap" and "Line numbers" |
| A number field has no `on_submit`, and does not read "120 000"                             | "Go to line" is a text field that reads the number itself. A phone shows its keyboard for letters |
| An element that shows a file has to be given that file's name                              | It is given                                                                                       |

## 3. The bar

**Since 2026-12-28 (owner) there is no bar above the text.** Find and "Go to" (it was "Line…") are icons in the header beside the name, and Wrap, Follow, Numbers and the encoding are behind "..." there, on a computer and on a phone. Size, encoding and
place stand under the text on both; "guessed" after the encoding says that fdash is not sure. The drawings below show the bar that was built first, and the rows of Find and "Go to" are as drawn.

`[x]` is a button, `(x)` a switch that stays pressed. The header with the name is not drawn.

**On a computer, before and now:**

```
before | 3.9 MiB · UTF-8   35 %, 1.4 MiB · Line 52,000      [Find] [Line…] (Numbers) (Wrap) (Follow) |
now    | 3.9 MiB · UTF-8   35 %, 1.4 MiB · Line 52,000      [Find] [Line…] (Wrap) (Follow) (Numbers) |
```

**On a phone, 412 px (13 units):**

```
before | 3.9 MiB · UTF-8                           |    now    | [Find] [Line…] (Wrap) (Follow) (Numbers)  |
       | 35 %, 1.4 MiB · Line 52,000               |           |                                           |
       |  [Find] [Line…] (Numbers) (Wrap) (Follow) |           |   the text                                |
       |   the text                                |           |                                           |
       |                                           |           | 3.9 MiB · UTF-8  35 %, 1.4 MiB · Line 52,000 |
```

At 412 px all five fit. On a narrower phone what does not fit goes into `[...]` from the end; the bar measures that itself.

**Find, open:**

```
before | [ needle________________ ] [↑] [↓] (Aa)  3 of 35                    [Stop] [✕] |
now    | [ needle________________ ] [↑] [↓] (Aa)  3 of 35                    [Stop]  ✕  |
phone  | [ needle_______ ] [↑] [↓] [...]  ✕ |     before on a phone: the field in a row of its own, all else under it
       | 3 of 35                      [Stop] |
```

| Difference                                 | Reason                                                                                                                                     |
| ------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------ |
| Numbers is the last one, not the third     | The last ones go into the menu first, and line numbers are switched least. This is a guess: nobody measured it                             |
| Find never goes into the menu              | It is what a viewer is opened for most, also a guess                                                                                       |
| On a phone the place stands under the text | A bar is one line now. The text gets the room of the second or third one. Agreed by the owner                                              |
| On a phone "3 of 35" has a line of its own | It has to be readable from 320 px on. The line is always there while the row is open, so the text does not jump. "Go to line" has the same |
| Pressing Find again closes its row         | The button looks pressed while the row is open. Ctrl+F goes back into the field then, and Escape and ✕ close the row too                   |
| "Go to line" has no words beside its field | The label of a field in a bar shows only while the field is empty; a screen reader says it always                                          |
| Notes are a line under the bar, not in it  | They are sentences and would be cut in a bar                                                                                               |

**The search belongs to the view, the row only to the plugin.** Marks, count and place in the matches live in the text's view and end with an empty search. The row shows what the view says. Another plugin may
put the field into its bar and has the same search.

## 4. What the user notices

- **A round trip** for Find, Line…, Wrap, Numbers and Follow. Measured in the spike of ADR-0060 against a simpler viewer: "Numbers" 52 to 53 ms instead of 16 to 17 on the slow network, about 40 instead of 20 in the
  phone profile. Scrolling, selecting, copying and typing into the field have none.
- **The next and the previous match** come without one, as the button carries the act. (In the spike, through the plugin, a match took 106 ms instead of 53.) The words "3 of 35" are the plugin's and follow a round trip later.
- **The line and the percent** run along while one scrolls, as today.
- **Searching while one types** in a small file: each change goes to the plugin and back before the search starts. Not measured.
- **Opening** needs no second round trip: the text is read at the tap, before the plugin answers, and shown with the plugin's first drawing. Section 8 has the numbers.
- **The plugin dies or hangs.** The rule for all screens: nothing is dimmed or taken away, only what needs the plugin rests.

  | Goes on                                                              | Rests                                                                       |
  | -------------------------------------------------------------------- | --------------------------------------------------------------------------- |
  | Scrolling, also into parts that are not loaded yet; line and percent | Find, Line…, Wrap, Numbers, Follow and their shortcuts; they look as always |
  | Selecting, copying, the marks; the next and previous match, Stop     | A new search, going to a line                                               |
  | Typing into an open field: it is kept and sent afterwards            | The words "3 of 35"                                                         |

  After a second a line says that the plugin starts again. Then row, search text and Follow are as before, from `saved_state`. Follow itself is done by fdash and goes on.
- **No connection:** the same, but only what is loaded can be scrolled to and searched. Today Wrap, Numbers and Go to a loaded place still work then; those rest.
- **After a reload** the open row, its text and Follow are there again, which before they were not. With Follow on, the end is shown and not the place.
- **Follow** of a file that is missing goes on, first every second and after ten times every ten seconds, and the switch stays pressed. From the tenth time on the reason is said, with Retry, which asks at once. Before, it was given up and the button let go.
- **"Stopped" in Go to line** is also said when the user scrolled away while the lines were counted, as the way to the line ended by that too.
- **Size and encoding are no longer read out when a text opens.** They were in a status of the toolbar; now they are a plain text in the bar, which a screen reader finds there. The status in a viewer is what comes of a
  search or a line, and "Loading…".
- **"Loading…"** stands in the place of a text that takes longer than 0.4 s, for every plugin with a text. Before, the icon and the name of the file stood there.
- **Escape** closes an open row first and then the viewer, wherever the focus is, as before, and held on it closes nothing else. This holds for every panel of a described screen, also in details that
  lie over it; only a dialog closes before a panel in it.
- **After "Stop"** the button is gone, and the focus is in its row, so Escape and Tab go on from there.
- **Shortcuts** stand in the settings and can be changed. Wrap and line numbers are no longer among the settings of the plugin; "Reset the view" takes them back.
  The one setting is a new one, "Break lines longer than" ([text-viewer.md](../architecture/text-viewer.md)).

**Upgrading from 0.13.1**, tried on 2026-12-28 with a core built from the tag, then this branch on the same state, port and browser, a text open and scrolled to line 457:

- The open tab shows its text again, from the beginning. The place that the page of the old viewer kept is not read; from then on the new viewer keeps it, over a reload too.
- Wrap (was off) and Numbers (was on) have their defaults, on and off. The old values stay in `plugin-data/text-viewer/settings.json`, where nothing reads them.
- No error in the browser or in the log, and no failed request.

## 5. The end-to-end tests

The expectations of the viewer before it stay, and the page objects learnt the new names. Changed in the specs, each because the behaviour differs on purpose:

| Test                                                         | Now                                                                        |
| ------------------------------------------------------------ | -------------------------------------------------------------------------- |
| `desktop-large-text`: "word wrap ..."                        | A viewer opened later has it, one that is open does not                    |
| `desktop-open-by-name`: "a viewer that goes by the name ..." | Until fdash knows what the file is the header has the focus, then the text |
| `mobile-large-text`                                          | A button may stand in "More"                                               |

The logic of the screen is tested in Rust with the harness, without a browser (`plugins/text-viewer/src/tests.rs`, run by `pnpm test:rust-plugins`).

## 6. Decided by the owner, 2026-12-28

1. **Wrap and Line numbers are kept by `remembered`.** One line of code each, computers and phones apart. A viewer that is already open in another tab does not change with it, and the two entries in the settings of the
   plugin are gone.
2. **The phone has the bar of section 3:** buttons at the top, what does not fit in "...", size and line under the text. Pictures of the real screen are shown to the owner before step 10 is merged.

## 7. What went with the viewer before it

fdash knows no viewer by its name any more. No plugin needs the old way: the viewer has a screen, and a tab draws the screen that a viewer declares, whichever it is.

- **The app:** `isTextViewer`, the view with its toolbar and panels (`text-view.tsx`, `text-body.tsx`, `text-toolbar.tsx`, `text-place.tsx`), the options read from the settings of the plugin `text-viewer`, the
  right to read with the token of a viewer, and `keepPlace` of the viewers. What the text element shares stays: the open texts, the drawing, the bars and the keys.
- **The text logic** (`rust/shared/text-model/src/viewer/`, `text-web`, contract `text-logic.ts`): the panels, their buttons and fields, the options as switches, the line with size and encoding, and the words of all that. The
  tests of it stay as tests of the element. What `TextViewer` has now is what an element needs, so the native app draws the same.
- **A check keeps it so** (`tooling/architecture/src/builtin-names.test.ts`): no source of the apps, the packages and the core has the id of a built-in plugin, or of what one contributes, in a text, also as a word of a longer one such as an address or a template. The ids are read from the
  manifests, so a new plugin is covered at once. A word that means something else has to be listed with its reason, and leaves the list when no source says it any more.

  | Word         | Where                                                                           | What it means there                                          |
  | ------------ | ------------------------------------------------------------------------------- | ------------------------------------------------------------ |
  | `checksum`   | contracts `command-categories.ts`, web-core `well-known.ts`, `command-icons.ts` | A category that commands of any plugin join, and its icon    |
  | `renditions` | contracts `handshake.ts`, `manifest-rules.ts`, the harness, `check_manifest.rs` | A capability, a field of the manifest and an export          |
  | `renditions` | `bindings.rs` of the SDK in Rust, `host_calls.rs`, `plugin_guest.rs`            | A function and an export of the plugin API                   |
  | `renditions` | `stores.rs` of the server                                                       | The folder of the cache and the name of its log lines        |
  | `renditions` | `rendition_index.rs`, `fs_rendition_cache.rs`                                   | A table of the database and the word in a sentence           |
  | `checksum`   | `zip_extract.rs`                                                                | The word in a sentence                                       |
  | `file-types` | `builtin_manifests.rs`                                                          | Tests about the manifests of the built-in plugins, not built |

## 8. How fast a text opens

Milliseconds from F3 to the first line in the page, median of 9 rounds (least to most), 2026-12-28, 14:53 to 15:06. A Windows PC, Chromium without a window. The rounds of both alternated, and one foreign process used about one
core. Before: `dev` at 170d04c00. Now: the core at 6be717340 and the web app at 5f9ebfd24. (Both are states of this branch before it was joined.)

| Text                           | Computer                | Slow line: 150 ms, 200 kB/s         | Phone: 60 ms, 1 MB/s, processor 4 times slower |
| ------------------------------ | ----------------------- | ----------------------------------- | ---------------------------------------------- |
| The first one, 2 KB            | 44 (35-52) → 64 (58-68) | 203 (197-213) → 209 (192-215)       | 178 (169-222) → 251 (220-266)                  |
| The next one, 2 KB             | 36 (25-40) → 36 (32-44) | 191 (180-205) → 201 (197-205)       | 127 (124-130) → 135 (130-146)                  |
| 1 MB                           | 49 (43-53) → 33 (30-34) | 1500 (1496-1505) → 1534 (1532-1537) | 400 (390-405) → 405 (394-428)                  |
| Another of 1 MB right after it | 40 (33-48) → 41 (26-45) | 3925 (3919-3928) → 3991 (3974-3994) | 632 (629-636) → 657 (407-667)                  |

Only the first text after the page was opened is slower in a way one could notice. The plugin's process is not the reason: it answers 16 to 18 ms after F3, and it starts in 9 ms (median of 25, 14 at most). With an idle plugin
that was stopped a text opens in 31 ms (29-38), before 38 (27-43).

**Where the time of the first one goes** (phone profile, median of 5 runs, ms; the first row is the time that passes, the others are the work of the page in it):

| Part                             | Before | Now   |
| -------------------------------- | ------ | ----- |
| From F3 to the text              | 170.8  | 237.7 |
| React                            | 18.6   | 44.2  |
| The rest of the app's code       | 58.2   | 80.9  |
| The code of described screens    | 0.5    | 29.4  |
| Checking the messages            | 0      | 6.5   |
| Requests, 4 in place of 1        | 0.6    | 5.0   |
| The text logic                   | 50.4   | 36.1  |
| Waiting, with nothing to work on | 10.1   | 1.6   |

So it is the first drawing of a described screen, whose code runs there for the first time, and not a wait. The next file has the same parts and takes 135 in place of 133 ms, as they run beside a read that takes as long.

Two single runs of 450 and 1872 ms, seen while other work ran on the same machine, were not seen again on a quiet one. The load is the likely cause; that is not proven.
