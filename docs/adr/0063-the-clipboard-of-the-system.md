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
- **Plain data where every item has a path:** `CF_HDROP`, `Preferred DropEffect` and the registered format `fdash clipboard`
  for fdash's own record, all set in one opening, so the files stay in the clipboard after fdash ends.
- **Otherwise an offer through OLE** (items in archives, and any later disk without paths): a data object with
  `FileGroupDescriptorW` (a tree with relative names, sizes, times, progress), `FileContents` as a read-only `IStream` for
  each file, `Preferred DropEffect` copy and fdash's record. No `CF_HDROP`, so that no program pastes a part and leaves the
  rest out. The list is asked for only when somebody wants it, and all of it or nothing is given. The bytes are asked for as
  they are read, as streams of the helper's link with the credit of its frames, so memory stays bounded. A file that ends
  before or after its size fails the read; it is never taken for whole. The object says it can be read in the background
  (`IDataObjectAsyncCapability`), so that Explorer's window does not wait.
- **A thread for each offer** (STA, with its message loop) holds the object and serves it until nobody holds it or a stream
  of it. A new copy takes its place on the clipboard and waits for nothing; **a paste that runs goes on**, as with any copy
  in Windows. When the helper ends, it takes back what is still on the clipboard (`OleIsCurrentClipboard`) and does not
  flush it: pastes that run fail. Another thread reads the link and another answers the app's questions.
- **Names are checked in the helper**, whatever the app sends: each segment has to be a name Windows takes as it stands (no
  `.` or `..`, separator, drive, stream, reserved character, device name, trailing dot or space), the relative path has at
  most 259 UTF-16 units, no two paths are the same without case, and a folder comes before what is in it. One name that does
  not pass refuses the whole paste; nothing is renamed or left out.
- **The vtables are written by hand** over `windows-sys`, in `fdash-os`: three small objects do not justify the `windows`
  crate.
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
