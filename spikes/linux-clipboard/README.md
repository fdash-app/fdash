# Trial: the clipboard of Linux (docs/progress/system-menu-plan.md, step 7)

Throwaway code. Ran on 2026-12-31 in a Docker container (`ubuntu:24.04`, Electron 46.0.0-beta.7, Nautilus 46,
Dolphin 23.08, sway, mutter 46.2, KWin 5.27) with its own Xvfb and headless compositors. Nothing ran on a real Linux
desktop.

Run in a Linux shell with Docker: `bash build.sh`, then `bash run.sh <script>`. **The containers get no display, no
socket, no mount and no network of the host** (under WSLg the clipboard is that of Windows); `safety.sh` refuses
otherwise.

| Script            | Questions                               |
| ----------------- | --------------------------------------- |
| `x11.sh`          | 1, 2, 3, 6                              |
| `dolphin.sh`      | what Electron reads of Dolphin's copy   |
| `wayland.sh`      | 4                                       |
| `delay.sh`        | 4: a write made 4 s after the key press |
| `fusetrial.sh`    | 5                                       |
| `nofusermount.sh` | 5: without `fusermount3`                |

## Answers

**1. Several formats at once from Electron's main process: yes.** `clipboard.write([new ClipboardItem({...})])` is
atomic. `xclip -o -t TARGETS` showed `text/uri-list x-special/gnome-copied-files application/x-fdash-clipboard` (and
`application/x-kde-cutselection` for a cut). Plain names and `electron application/osclipboard;format="..."` gave the
same targets. Chromium adds `application/vnd.portal.filetransfer` and `.files` by itself. **No helper is needed for the
clipboard.**

**2. Nautilus and Dolphin paste it, copy and cut: yes.** Names `a b.txt`, `žluťoučký kůň.txt`, `100% hotovo %20.txt`
arrived unchanged; after a cut the source folder was empty. What they copy can be read: **yes, with one trap.**

- Nautilus: `text/uri-list` and `x-special/gnome-copied-files` (`copy` or `cut` in the first line).
- Dolphin: `text/uri-list` read by Electron is **empty**, though `xclip` shows it in the clipboard. It reads well from
  `application/x-kde4-urilist`, a cut from `application/x-kde-cutselection` = `1`. A source with `text/uri-list` alone
  reads well, so Chromium seems to prefer the portal target that Dolphin adds (guess, not proved; no portal FUSE ran).
- So read in this order: `x-special/gnome-copied-files`, `application/x-kde4-urilist`, `text/uri-list`.

**3. Content after the owner ends: no.** After Electron, Nautilus or Dolphin ended there were no targets (no clipboard
manager ran). The app keeps running, so it matters only after quitting fdash; real desktops may have a manager
(not tested).

**4. Wayland.**

| Compositor | Data control (`wayland-info`)  | Helper without a window | Electron without a key press | Electron after Ctrl+C |
| ---------- | ------------------------------ | ----------------------- | ---------------------------- | --------------------- |
| sway       | `zwlr_data_control_manager_v1` | yes (`wl-copy`)         | no                           | yes                   |
| mutter     | none                           | no (`wl-copy` exit 1)   | no                           | yes                   |
| KWin 5.27  | `zwlr_data_control_manager_v1` | yes (`wl-copy`)         | no                           | not tested            |

"No" means the write answers as done and nothing is in the clipboard: it **fails silently**. Ctrl+C was a virtual
keyboard (`wtype`; mutter's RemoteDesktop interface). A write 4 s after the key press still worked on sway and mutter. A
mouse click or a touch as the trigger was not tested. GNOME has no data control, so **on Wayland the app itself has to
write**, not a helper.

**5. FUSE: yes.** `trial-fuse` (crate `fuser` 0.15, MIT, `default-features = false`, 676 kB, no libfuse linked) showed one
file made on read. Nautilus and Dolphin pasted its 5 MiB with the right content; nothing read it before the paste.

- It needs `/dev/fuse` and the setuid `fusermount3` (package `fuse3`). Without it: `mount failed`.
- Ubuntu's `xdg-desktop-portal` depends on `fuse3`. Fedora and Debian desktops: not tested (the same portal, from
  memory). A deb can name `fuse3`. An AppImage can call the system's `fusermount3`: not tested.
- The pasted copy kept the mode `-r--------` of the file: the product must give 0644 and 0755.
- After SIGKILL **and** SIGTERM the mount stays; `ls` says `Transport endpoint is not connected` and a new mount there
  fails. `fusermount3 -u` cleans it. `AutoUnmount` of this `fuser` asks for `user_allow_other`: unusable.

**6. After a cut is pasted.** Nautilus empties the clipboard. Dolphin replaces it with the new places of the files (a
plain copy of them).

## Recommendation

- **The app owns the clipboard**, the same code on X11 and Wayland: a third `SystemClipboard` in the main process, with
  `text/uri-list`, `x-special/gnome-copied-files`, `application/x-kde-cutselection` (cut only) and fdash's record in
  one write. Write only as the answer to a key or a click in the window.
- **A helper only for the folder of FUSE** (items in archives), in Rust with `fuser`, fed over the link of the Windows
  helper. It mounts below `$XDG_RUNTIME_DIR`, unmounts on SIGTERM and at quit, cleans stale mounts at its start, and
  keeps an older folder while a file in it is open. A cut from an archive is a copy.
- **Without FUSE** items in archives paste only in fdash and the message says so. No temporary folder as a fallback.

Nothing found makes the feature unreasonable on Linux.

**CI (not tried there):** the app's clipboard on Xvfb with `xclip` as the other program, on sway for Wayland, the helper
on a runner with `/dev/fuse`. Nautilus and Dolphin stay a manual run like this trial.

**Only a real desktop tells:** GNOME and KDE with their clipboard managers, KWin after a key press, a copy by menu or
touch, XWayland, Flatpak and Snap programs (portal, and whether they see the folder), the AppImage and the deb, and
whether a newer Ubuntu's AppArmor rules let `fusermount3` mount below `$XDG_RUNTIME_DIR`.

**Size, as steps that each end in one commit:**

| Step | What                                      | Size                                                              |
| ---- | ----------------------------------------- | ----------------------------------------------------------------- |
| 7a   | Clipboard of Linux in the app, real paths | Small: TypeScript alone, less than step 5                         |
| 7b   | Folder of FUSE for items in archives      | The largest: a Rust helper and packaging, about as much as step 6 |
| 7c   | Try the packages on a real GNOME and KDE  | A person at a Linux computer                                      |
