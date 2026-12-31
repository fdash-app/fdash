# Plan: fdash's own screens from our components, before the native app

**Wanted by the owner (2026-12-31), not begun. Each step needs the owner's word.** What the owner decided is marked so; the rest is a proposal, and nothing was tried.

## The goal

**Decided by the owner:** as much as possible of fdash's own user interface is rewritten to our components **before** the native app in Rust is built. Only then is it
decided, part by part and with a reason, what stays outside of them.

Why before and not with it: the native app will one day replace Electron. What is described once is drawn by the web and by the native app, so the more is moved
before, the more both share, the less the native app has to build, and the smaller is the difference between the two that a user sees. The web app gains little
by itself; it is the preparation.

"Our components" are the elements of described screens ([ADR-0050](../adr/0050-described-screens-for-plugins.md),
[described-screens.md](../architecture/described-screens.md)): a description says what is there, a drawing says how it looks. Screens of plugins, the text viewer and
the text editor work so already. fdash's own settings, dialogs, jobs, tabs and panels are React components over the logic of web-core.

## Two layers

1. **What is shared:** the description, the state, and the decisions (what a key, a click or a tap does, what fits, what is offered).
2. **What each user interface has of its own:** drawing, measuring, scrolling, touch, text input, focus of the system, accessibility.

A part that must be fast is no reason to stay out. It has to be **one large component** which draws by itself, as the text element does, not a description of
every line that travels at each key.

## A list that takes the look of its row

Wanted by the owner: one component for long lists, and a component given to it that draws each item from its parameters, so that the same list serves many things.

- **The list** knows nothing of what is in it. It has scrolling, only the rows in sight, the cursor, the selection, keys, mouse and touch.
- **The row** is a description with places for the fields of an item ("an icon here, the name here, the size at the end").
- **The parameters** are the data of one item. The user interface puts them into the description by itself.

The row is a description and never a call of the author's code for each row: a plugin runs in another process, and quick scrolling would wait for it. What is there
already: the table asks only for a window of rows around what is visible. It has fixed columns; the row given by the author is new.

It would serve files, jobs, results of a search, tabs, bookmarks and the lists of plugins. Questions for its trial:

| Question                  | Proposal                                                                                                                        |
| ------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| Height of rows            | A few fixed heights; any height only in short lists. Lists with one height for all are the quick ones, in the web as in GPUI    |
| Speed of the file list    | Not slower than today's own list: scrolling and a held arrow key with 100,000 entries, on a computer and with a phone's profile |
| Is the table a case of it | Best yes: the table is the list with a row made of columns. Two kinds of long lists side by side would be a step back           |
| What a row may hold       | Icon, picture, texts of a semantic type, a tag, progress, a few buttons. No field and no nested list                            |

## The question to answer first

A plugin sends its description from its own process. For fdash's own screens somebody has to make it, and web-core, where their logic is, is TypeScript, which a native
app in Rust cannot run. So the descriptions of our own screens help the native app only when what makes them is shared as well. Options:

- **In Rust, as WebAssembly in the web app,** as the logic of texts is shared today. Fits the decision that logic exists once. Costs size and start time in the browser, to be measured.
- **In the core,** which sends the description as a plugin does. Little to load, but every key of such a screen goes over the network, and the page needs the core for its own settings.
- **In TypeScript for now,** and moved later. The quickest start, but most of the work is then done twice.

Proposal: try the first with the settings, and decide from its numbers.

## What the native prototype already gives

A prototype of the native app stands on branches of 2026-12-26 and 27 ([HANDOFF.md](HANDOFF.md#the-native-app) names them and how far behind they are). It is **older than
the aim of this plan** and hundreds of commits behind `dev`, so it is a source of parts and findings, not a base to merge. Read in its documents and its tree for this plan;
nothing was built or run again.

| What is there                                                                                            | Use here                                                                                                                                                                                                                                                  |
| -------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `screen-model` on `feat/shared-screens`: the logic of described screens in Rust, without core or drawing | **The first thing to look at in step 1.** It answers half of the question above: session, tables, arrangement, words, about 4,900 lines, held to the same shared cases as web-core (3,200 lines). It lacks the elements of ADR-0060 and all changes since |
| `gpui-ui/src/views/screen` there: the drawing of described screens in GPUI                               | Proof that one description is drawn by both. Editing, ranges, dialogs, details, filters and plans work; pictures, settings and choosing files are missing                                                                                                 |
| `app-model`: folders, rows, tabs, panels, keys, menus, dialogs, jobs in Rust without a user interface    | A model for the logic of steps 3 to 6. It was written a second time beside web-core, which is what this plan wants to end: take ideas and tests, and let the shared code replace it                                                                       |
| `gpui-elements.md`: what GPUI can draw of a description, and what a description must avoid               | Check every new element against it, the row of the list first. GPUI's quick list has **one height for all rows**, and no code may be called for a row while drawing: both rules of the list above                                                         |
| Measurements in `gpui-prototype.md`                                                                      | 100,000 entries: reading, making and sorting the rows took 248 ms in Rust as WebAssembly and 466 ms in web-core, one run each. The whole logic of that day as WebAssembly was 0.67 MB with Brotli, which is what the start of the web app must bear       |
| Pages of plugins below GPUI's drawing, on Windows and Linux                                              | Nothing for the steps before the native app; kept for step 8                                                                                                                                                                                              |

Its open question belongs to step 1 as well: whether the web app moves its logic of described screens to the shared crate. Without that, logic stays written twice whatever
is described. Two values about size cross the border between logic and drawing there (the width of a screen, and how many rows a page has); the owner has not said yes to them yet.

## Steps

| Step | What                                                                                                             | Why there                                                                                       |
| ---- | ---------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------- |
| 1    | Trial: one page of the settings (Locations or Appearance), and the question above, beginning from `screen-model` | Rows, switches and choices: every element exists                                                |
| 2    | The settings as a whole                                                                                          | Plugins' settings are forms by a schema already                                                 |
| 3    | Dialogs and forms: rename, conflicts, copy to, installing a plugin                                               | Many small ones with the same parts                                                             |
| 4    | The list with a given row, tried with jobs                                                                       | Jobs are few, change often and look different on a phone                                        |
| 5    | The file list on it, measured beside today's                                                                     | The hardest: speed, keyboard, mouse, touch, thumbnails, columns of plugins                      |
| 6    | Bars, menus, tabs and panels                                                                                     | Their content is data of web-core already; the arrangement differs by device                    |
| 7    | The review: what stays outside, each with its reason, in an ADR                                                  | A decision of the owner, made knowing it                                                        |
| 8    | The native app                                                                                                   | Begins with everything above shared, on `dev`, taking the parts of the prototype that still fit |

After each step the app works as before and can be released; the old code of a part goes in the same step. A step that makes something worse for the user, or whose
glue eats what is saved, stops and goes to the review of step 7.

## What will probably stay outside

Guesses, for step 7 to confirm: pages of plugins in a frame (a PDF is a web page), dragging files between windows and other programs, gestures of a phone, windows and
their title bar, and how panels are laid out on each device.
