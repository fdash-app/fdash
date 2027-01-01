# Handoff: going on without the conversation

Written on 2026-12-28, brought up to date on 2026-12-31, for a new coding session, or a person, that knows only this repository. It says what to read, how the owner wants the work done, where things
stand and what must not be lost. What is done and what is next stands in [STATUS.md](STATUS.md); correct both when they are no longer true.

**Nothing new starts before the owner's yes.** What was begun is finished and released first (owner, 2026-12-28).

## Read in this order

1. `AGENTS.md`: the hard rules. [brief.md](../brief.md) goes before it.
2. [STATUS.md](STATUS.md): what is released, what is in work, what waits for a yes.
3. [architecture.md](../architecture.md), then the topic file of the part you touch.
4. The plan of what you go on with: STATUS links them. The last one worked on is [roots-manager-plan.md](roots-manager-plan.md) (storage and Locations): parts 1 to 3 are done, part 4 waits for the owner. Every plan has such a table or says at each step whether it is done; correct it in the same commit as the code.
5. [later.md](later.md): ideas and known gaps. [open-questions.md](open-questions.md): what only the owner decides.
6. When needed: [testing.md](../testing.md), [releasing.md](../releasing.md), [plugins.md](../plugins.md), the end of [decisions-log.md](../decisions-log.md); for viewers and editors [ADR-0060](../adr/0060-viewers-are-plugins-composed-of-elements.md), [ADR-0061](../adr/0061-editors-are-plugins-over-a-changed-file.md) and their plans.

Plans that begin with **Finished** or **History** are background.

## How the owner wants the work done

- Talk to the owner in Czech. Everything in the repository is English, without an em dash.
- **Decide what has a clearly better answer yourself** and record it (decisions log, ADR, STATUS). Ask only what is important and unclear, with options, recommendation, confidence, default and cost of
  change. Corrections of the brief that follow from a decision already made need no question.
- Before a push to `dev` the commits are joined, one for each meaningful change; only what is not in `dev` yet, never by force.
- Commits have no `Co-Authored-By` or session trailers, even if a tool asks for them. The owner is the only author.
- **A release, a tag and a push to `main` need the owner's yes each time.** Never force-push. Versions stay below 1.0 until the owner says so, those of the SDKs too.
- **Maintainability first:** a change touches one component, token, port or module. One source of truth held by a check is better than a convention. Rules, no exceptions that a user or an author has to know.
- One thing is written in one way. A second way needs a reason and a use of its own.
- What the user sees is shown to the owner before it is merged: pictures, or something to try.
- **No differences between Windows and Linux** unless they are needed or of great use (owner, 2026-12-31).
- **The native app is to replace Electron soon** (owner, 2027-01-01). Before desktop work say what of it stays: what is in the core or a crate does, Electron's wiring and drawing in the web list do not. Where much would be written again, tell the owner that it is better done after the native app.
- Finished things go to `dev` together, in one round of CI, first on `ci/next`, then the same commit to `dev`.
- Fix flaky tests at their cause. After every push look at CI and mend a red one first.
- Files for tests and trials are invented ones below `.test-tmp/`; files of the owner are never touched. No test opens the clipboard of who runs it, starts a program of the system or shows a window on their screen ([testing.md](../testing.md)).
- The repository is public: nothing private about the owner, their machine or network, and nothing about the inside of the plugin that lives outside this repository.

## Where things stand

What is released, what waits in `dev` and what comes next stands in [STATUS.md](STATUS.md), and only there. Three things that are easy to miss:

- **HTTP 8.0.0 is open** until 0.17.0 is released: it may change without a new number, 7.1.0 and plugin API 0.7.2 may not.
- **`dev` publishes betas** of itself whenever what ships has changed; moving `main` is the release ([releasing.md](../releasing.md)).
- **Neither SDK is published**, and this release does not change that (owner, 2026-12-28); [releasing.md](../releasing.md) "SDKs" says what the Rust crate still needs.

## Branches

A branch marked "local" was never pushed: it is only in the clone it was made in, so ask the owner for it. Many other local branches were merged under new hashes, which `git cherry origin/dev <branch>`
cannot always tell: compare the content before you take one for unfinished work.

**Unfinished work**

| Branch                                                                                                                            | What it holds                                                                                                         |
| --------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------- |
| `feat/large-edit` (local)                                                                                                         | Step 8b of the editors, paused, [large-edit-handover.md](large-edit-handover.md). Its last commit is work in progress |
| `spike/typing-trial` (local)                                                                                                      | The page with which typing was tried on a phone                                                                       |
| `backup/locations-in-core` (local)                                                                                                | Folders connected in the core: given up on 2026-12-31, not to be taken up again                                       |
| `spike/image-element` (local)                                                                                                     | The trial of step 13. Never to be merged; the plan has what it found                                                  |
| `feat/viewer-made-ahead`, `docs/page-toolbars` (local)                                                                            | ADR-0059: components of fdash in pages of plugins, and one viewer page loaded ahead. Not in `dev`                     |
| `proto/gpui-desktop`, `feat/shared-logic`, `feat/shared-screens`, `proto/pdf-on-wayland`, `proto/shared-viewer-logic` (on GitHub) | The native app, see [below](#the-native-app). Has ADR-0054                                                            |

The numbers 0054 and 0059 of ADRs are taken by these branches: a new ADR gets another one.

**Backups, never to be deleted**

- On GitHub: `backup/dev-before-squash`, `backup/rust-core-before-squash`, `backup/dev-before-final-squash`, `backup/dev-before-release-squash`. Hashes in old reviews, plans and logs are found only there.
- Local: every other `backup/*`.

`ci/*` on GitHub only start CI. `rust-core` there is an older state of what `dev` has.

## The native app

**Before it** come fdash's own screens from our components ([own-screens-plan.md](own-screens-plan.md), owner 2026-12-31).

A prototype of a desktop app without Electron, drawn with GPUI, in Rust, over the unchanged core as a child process. Its code is public since 2026-12-28, on five branches of this repository, with the licence of fdash
(AGPL-3.0-or-later). Nothing that ships depends on it. **Going on with it needs the owner's yes.**

| Branch                      | What it holds                                                                                                                                    | Contains                                       |
| --------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------- |
| `proto/pdf-on-wayland`      | Trials of web pages (PDF) on Linux, and below GPUI's drawing on Windows                                                                          |                                                |
| `proto/gpui-desktop`        | The app itself in `apps/desktop-native/`, with pages of plugins below its drawing; ADR-0054                                                      | the one above                                  |
| `feat/shared-logic`         | `dev` of 2026-12-27, the first trial of one logic for texts, the movable line between the panels                                                 | both above                                     |
| `feat/shared-screens`       | Described screens in the app: opened, edited and drawn by a crate of their own (`screen-model`)                                                  | the three above                                |
| `proto/shared-viewer-logic` | **The newest.** The text logic shared with the web app, which became [ADR-0058](../adr/0058-fdash-draws-texts-itself.md), on the state of 0.12.0 | the first three, **not** `feat/shared-screens` |

**Read there:** `docs/progress/gpui-prototype.md` (architecture, what works, what is missing, measurements), then `gpui-elements.md`, `native-web-view-windows.md`, `native-web-view-linux.md`, `shared-screens.md` and
`shared-viewer-logic.md` beside it.

**Build and run,** on the branch, after `pnpm install`:

```
pnpm build:rust
cargo build --release --manifest-path apps/desktop-native/Cargo.toml -p fdash-native
apps/desktop-native/target/release/fdash-native
```

It has a data folder of its own and shows the home folder read-only and a folder with sample files. Its check is `pnpm exec tsc -b && node apps/desktop-native/tools/check.mjs`; `pnpm check` does not build it. The commands are those of its document;
they were not run again for this handover.

**Known to be behind:**

- `proto/shared-viewer-logic` is 237 commits behind `dev` of 2026-12-28 (9b4da5073), and a trial merge of the two has 62 conflicts. It has HTTP API 6.4.0 and plugin API 0.6.2.
- It asks for pages of plugins, renditions and files at the addresses without `/public/`, which are gone with HTTP API 7.0.0.
- It does not know the elements of [ADR-0060](../adr/0060-viewers-are-plugins-composed-of-elements.md), and its text viewer is code of its own app, not a plugin.
- Its ADR-0058 is an older text under the same number; the one on `dev` holds.
- Missing for users: files on the clipboard, properties, bookmarks, settings, thumbnails, uploads and downloads, an installer, updates. By its documents, nobody has yet seen its viewers and the pages of plugins on a real screen.

**The next work would be:**

1. Merge `dev` into `proto/shared-viewer-logic`, then `feat/shared-screens` (5 conflicts between the two today). Take generated files from `dev` and make them again.
2. Move to the addresses below `/public/` and the current APIs.
3. A look at it at a real screen with the owner; `tools/try-web-view.mjs` says what to look at.
4. Draw the elements of ADR-0060 and pass the shared cases ([viewers-as-plugins-plan.md](viewers-as-plugins-plan.md) "The native app").
5. What is missing for users, first on Windows. Logic is not written twice: it goes into a crate that both apps use.

## Never verified

Say so when you report, and do not take a green CI for it:

- a real phone (typing, gestures, memory, the keyboard over a field), Safari and Firefox for the text that fdash draws (ADR-0058) and for described screens
- real screen readers (NVDA, TalkBack, VoiceOver)
- real keyboards other than US ones, a real keypad, a Mac
- the desktop app with the newest batches used by hand; Wayland
- the clipboard with Explorer itself, and files opened by the shell of Windows: CI tries the calls with a program of its own, nobody has yet used it by hand
- the desktop app on a real Linux computer: files opened with `xdg-open`, the file manager
- the text viewer as a plugin: its killed process and a cut connection in end-to-end tests, changed shortcuts and the order of the menu on a phone, Linux, `pnpm measure:startup`
- a select in the header of a tab in Firefox and Safari
- network shares (SMB), exFAT on Linux, a power cut. FAT32 and exFAT were measured on Windows for moves only ([file-jobs.md](../architecture/file-jobs.md))
- a disk that really hangs: tests only simulate it (`--faults`)
- the README's quick start by a person on a clean machine

## Traps

- After a rebase or a merge run `pnpm gen:rust-contracts` and `pnpm api:update`, also without a conflict: git joins the generated vectors without a word, and wrongly. Never merge them by hand.
- A released fingerprint in `packages/contracts/api/` never changes. HTTP 8.0.0 can still change until a release marks it (`pnpm api:update --release`).
- `pnpm check` leaves out the plugins in Rust and the end-to-end tests: `pnpm test:rust-plugins`, `pnpm test:e2e`.
- Several heavy runs at once make timing tests fail: run them one after another before you look for a fault.
