# ADR-0063: The desktop app uses the clipboard of the system through a helper process

- **Status:** Accepted (the points marked "owner": 2026-12-31; the others were decided while building it)
- **Date:** 2026-12-31

## Context

Files copied in fdash should paste in Explorer and the other way round (docs/progress/system-menu-plan.md, part A).
Electron itself probably cannot write a list of files on Windows. The data in a clipboard is written by any program, and
a program that hands it over late or wrongly must stop neither the window nor the core.

## Decision

- **The app reads and writes the clipboard, never the core** (owner): the clipboard belongs to the computer the user sits
  at. The core only turns a `VfsPath` into a path of the system and back (`item.locate`, `item.identify`, ADR-0062).
- **No page sees a path of the system** (owner), nor the record below: the page sends and gets `VfsPath`, and the main
  process composes and reads what stands in the clipboard.
- **A helper of its own on Windows:** `fdash-clipboard.exe`, the crate `fdash-clipboard`, with the calls in
  `fdash-os` as they need `unsafe`. The main process starts it at the first use and keeps it; it ends with its stdin.
  It takes no arguments and speaks over stdin and stdout in the frames of ADR-0014, with the messages of
  `contracts/src/ipc/clipboard-link.ts`: write, read, and clear if the clipboard is still in the state that was read
  (its sequence number, used only for this). It logs no path or name. A question longer than 10 seconds, or a helper
  that dies, answers `failed`; the helper is killed by its process and the next question starts another.
- **Plain data for now:** `CF_HDROP`, `Preferred DropEffect` and the registered format `fdash clipboard` for fdash's own
  record, all set in one opening, so the files stay in the clipboard after fdash ends. Files that have to be fetched only
  when they are pasted (in archives) need OLE and come with their own step.
- **A cut is a move and no copy:** what is read is a cut only when the effect names a move and not a copy too. A program
  that offers both means a copy, as a wrong move is worse than a wrong copy.
- **Bounded and checked:** at most as many paths as a plan has sources, a list of at most 16 MiB with its terminator and
  wide characters (an ANSI list is refused), a record of at most 8 Mi units (a longer one is left out). A clipboard that
  another program holds is tried five times within a tenth of a second, then `busy`.
- **Which fdash wrote the record:** the record is JSON that the main process writes, with `run`, a random id made anew at
  each start of its core. A record with another `run` is not read for its `VfsPath`s: they could name other places, as the
  roots are read at each start and another fdash has its own. The paths of the system beside it are then translated as
  those of any program. Items without a path of the system are lost with the record.
- **In the app** a port `SystemClipboard` beside `SystemActions`, with the helper's client for Windows and a recorder for
  tests, chosen in one place by the same variable as for the system's programs. Linux has none yet.

- **From source only when asked:** an app that is not packaged starts the helper only with `--fdash-use-clipboard`, which
  the `start` script passes, so that no test which forgot its recorder can reach the clipboard of who runs it.
- **A cut is used once:** the main process remembers the state of the clipboard it gave for a paste, gives it no second time
  while it is pasted or after it was, and empties the clipboard only when the core took the job.

## Alternatives considered

- A native module in Electron: an error in it or a slow program would stop the window, and it has to be built for each
  version of Electron.
- The core reads the clipboard: the core need not run where the user sits.
- A hash of the roots and an id of the installation stored in the data folder, instead of `run`: more to keep in step for
  the same answer in all cases that matter.

## Consequences

- One more executable in the Windows packages, with its own size limit (docs/releasing.md).
- **The real calls of the clipboard are tested in CI alone** (`rust/crates/os/tests/system_clipboard.rs`, with Windows
  PowerShell 5.1 as the other program): a test may never open the clipboard of who runs it, and a runner's is nobody's.
  They need `FDASH_TEST_SYSTEM_CLIPBOARD=1`, which only the workflow sets, and `GITHUB_ACTIONS=true`. A window station
  of a test's own has a clipboard of its own, but in one made with `CreateWindowStationW` without a name,
  `OpenClipboard` was refused (2026-12-31, Windows 11, a normal user). The layout of the list of files, the helper's
  link and answers over a stand-in, and the app over a fake helper and the recorder are tested everywhere.
