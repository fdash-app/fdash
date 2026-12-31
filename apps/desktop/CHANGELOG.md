# Changelog of the fdash desktop app

What changes for people who use the desktop app. It has fdash itself inside, whose changes are in
[the changelog of fdash](https://github.com/fdash-app/fdash/blob/main/CHANGELOG.md); the release notes name the version. The
style is that of [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Until 1.0, a new minor version (0.2.0) has new
features and may break things, which "Breaking changes" then names first; a new patch version (0.1.1) only fixes.

## 0.8.0

### Breaking changes

- The app no longer writes a `fdash.toml` with your home folder. It shows your drives, and your home folder as "Home". **If you have a `fdash.toml` with `[[roots]]` or `[desktop]` in it, take those lines out, or the app does not start.** Bookmarks, tabs and a home folder setting that pointed at the old root `home` no longer lead anywhere; make them again.

### Added

- On Windows, copy and cut in fdash paste in Explorer and other programs, and what you copied or cut there pastes in fdash, as a job with progress, questions about existing names and undo. In the desktop app on Windows no copy waits with the jobs any more: a message says what was copied, and Ctrl+V pastes the files copied last, wherever that was. Files inside an archive paste in Explorer too: they are read as they are pasted, so fdash has to keep running until the paste ends. When something copied there cannot be given to Explorer as it is (a link, a name Windows does not take, more than 50,000 files and folders), it pastes nothing rather than a part.
- "Show in Explorer" ("Show in file manager" on Linux) in the menu of a file or folder shows it in the system's file manager. "Open in the default program" opens a file in the program of the system, also an archive, and "Open with…" offers it too.

### Changed

- Enter and a double click now open a file in the program of the system, as they do elsewhere on your computer; a program starts (on Linux, a script opens as a text). Folders and archives open in fdash as before, and so do files inside an archive. F3 shows a file in the viewer of fdash and F4 edits it, as before.
- On Windows, paths are written as Windows writes them: `\C:\Users` in the path bar, `C:\Users` in its field and from "Copy path". A path copied in Explorer can be pasted into the path bar, also with the quotes of "Copy as path", and the other way round.

## 0.7.0 - 2026-12-30

## 0.6.0 - 2026-12-29

### Added

- There is a beta of the app, "fdash beta", which you can install beside fdash. It has its own data and touches nothing of yours. [The README](https://github.com/fdash-app/fdash/blob/main/README.md#betas) says where to get it.

### Changed

- A right click on the title bar of a window with one tab opens the menu of the tab instead of the window menu of the system. When you open the settings of a plugin from there, the main window comes to the front, also when it was minimised.

### Fixed

- The desktop app has the icon of fdash instead of the icon of Electron.

## 0.5.0 - 2026-12-29

### Changed

- The title bar with the tabs is 4 px lower, as high as the tabs of fdash in a browser.

## 0.4.0 - 2026-12-27

### Breaking changes

- The file with your folders is `core/fdash.toml` in the app's data folder now (on Windows `%APPDATA%\fdash\core`). The app writes a new one with your home folder at its next start and does not read the old `fdash.yaml` any more, but leaves it there: if you added folders, made one read-only or switched the drives off, write that into the new file and start the app again. Until then the app shows your home folder and all drives, and all of them can be changed. A folder looked like `- id: media` with `path: 'D:\Media'` below; now it is

  ```toml
  [[roots]]
  id = "media"
  path = 'D:\Media'
  ```

- Going back to 0.3 needs a step by hand: it does not start any more once this version has run, because this version upgrades the job database (`fdash.db`) at its first start. Back up the folder `core` in the app's data folder before you update; to go back, stop fdash and restore that backup.

### Changed

- The app has fdash 0.12.0 inside. What is new in it is in [the changelog of fdash](https://github.com/fdash-app/fdash/blob/main/CHANGELOG.md).

### Fixed

- Closing a window while something you typed in a plugin's screen is not sent yet asks whether to close it or to stay. Nothing happened, and nothing said why.

## 0.3.0 - 2026-12-26

### Added

- The app has fdash 0.11.0 inside. What is new in it is in [the changelog of fdash](https://github.com/fdash-app/fdash/blob/main/CHANGELOG.md).

### Changed

- **Going back to 0.2 needs a step by hand:** 0.2 does not start any more once this version has run, because this version upgrades the job database (`fdash.db`) at its first start and, when you change a setting, the settings (`users/<user>/settings.json`). Back up the folder `core` in the app's data folder before you update; to go back, stop fdash and restore that backup.

## 0.2.0 - 2026-12-25

### Added

- Install and update plugins from the fdash plugin repository inside the app: "Available" and "Check for updates" on the plugins page. The app asks the repository only then.

### Changed

- **Going back to 0.1 needs a step by hand:** 0.1 does not start with the list of plugin states (`plugins/state.json`) that this version writes, from the first plugin you install, remove or switch on or off. Stop fdash and restore your backup of the folder `core` in the app's data folder. Without a backup, move that one file away: your plugins and their data stay, and every plugin is switched on again.

### Fixed

- The page of a plugin no longer has a second X in its header. Close the page with the X of its tab or with Alt+W.
- In the dark theme the panel no longer flashes in a lighter grey while a viewer or a plugin's page opens.
- With the theme set to dark on a light system, or the other way round, fdash and a viewer's own window start in the chosen theme and no longer flash in the other one.

## 0.1.0 - 2026-12-25

The first release of the desktop app, a preview: fdash on your own computer, without Docker, a server or a login.

**Until 1.0, an update may set stored settings, tabs and jobs aside and start with defaults.** Your own files are not
touched by that.

**Known limits:** the app is built on a beta version of Electron. The files are not signed, so Windows warns about an
unknown publisher (choose "More info", then "Run anyway"). The app does not update itself, and there is none for macOS.

### Added

- The panels, jobs, viewers, archives and plugins of fdash 0.9.0 for the files on your computer.
- Your home folder and all drives are there from the start; on Linux the whole file system is one entry. More folders, folders for reading only and the switch that hides the drives are in the file `core/fdash.yaml` in the app's data folder.
- For Linux (x64) an AppImage and a deb package (glibc 2.34 or newer, such as Ubuntu 22.04 or Debian 12).
- For Windows (x64) an installer, which is experimental.
