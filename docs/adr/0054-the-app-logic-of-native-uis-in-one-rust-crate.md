# ADR-0054: The app logic of native UIs in one Rust crate

- **Status:** Proposed. A prototype exists (`apps/desktop-native/`, [gpui-prototype.md](../progress/gpui-prototype.md));
  replacing the Electron app is not decided by it.
- **Date:** 2026-12-26

## Context

The owner wants to know whether a native desktop app in GPUI can replace the Electron app, above all for speed and
memory, and expects a phone app later, perhaps in another framework. The logic of the user interface (tabs, cursor,
marks, sorting, commands, keys, jobs, dialogs) lives in `packages/web-core` in TypeScript, which a native app cannot call.
The drawing has to stay small and replaceable without making it hard to read.

## Decision

1. The logic of native user interfaces is one Rust crate without a framework, files, clock or threads. Events go in,
   effects and plain view models come out (`App::handle`, `view`). A drawing decides nothing a second drawing would
   have to decide too.
2. The core stays a process of its own and is reached over the link the Electron app uses.
3. What is data comes from one source, exported from the web app: commands, keymap, menus, texts, theme and icons. Rules
   that exist in both languages are held together by vectors made from web-core.
4. The aim is one implementation: when a native app is going to ship, the web app takes the crate as WebAssembly part by
   part and web-core shrinks. Two implementations are a state to pass through, not to stay in.
5. The prototype has a Cargo workspace of its own, and nothing that ships depends on it.
6. Components are our own small kit on `gpui`; `gpui-component` is not used.

## Alternatives considered

- **A Rust port beside web-core for good.** Every rule and every fix twice.
- **web-core in an embedded JavaScript engine.** One implementation at once, but QuickJS has no `Intl`, needed about
  three times as long as V8 for the same folder, and puts a serialised border inside the app, on a phone as well.
- **Only shared data and vectors.** The way it starts; alone it leaves the rules twice.
- **`CoreApi` inside the app's process.** Saves one process and JSON, loses the isolation from hanging disks and driver
  crashes. Possible later behind the same port.
- **`gpui-component`.** Has nearly all controls, but its base brings Markdown, HTML and editor crates; six controls were
  enough. To be looked at again when forms of plugins must be edited.

## Consequences

- Another framework or a phone app is a new drawing: about 3,600 lines in GPUI, 225 as text.
- The crate runs in tests without a window, and compiles to WebAssembly without imports (0.67 MB compressed).
- While both exist, a change of a rule in web-core needs the same change in the crate; the vectors show only what they
  cover.
- Web pages of plugins have no place in a native app without a web view, so described screens (ADR-0050) come first.
- Updates, installers, tray, and dragging and copying files to other programs have to be built before Electron can go.
