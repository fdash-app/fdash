# Addresses and browser history (M4)

Part of the [architecture overview](../architecture.md).

Brief 11.12. The address names the active tab's folder and the browser's Back and Forward walk the
folder changes of all tabs.

- `web-core/navigation/folder-address.ts`: `addressOf(location)` is `/?path=` plus the URL-encoded
  text form (`/`, `:` and `@` stay readable), `/` for the roots overview; `pathTextOfAddress` reads
  it back (other parameters ignored, `+` as a space); the core parses the text, which is never read
  in the style of a typed path. The browser adapter replaces only the `path` parameter and keeps the others (a share)
  verbatim, so no URL serialiser rewrites the folder's encoding.
- `web-core/navigation/timeline.ts`: the pure timeline. Each entry fdash writes stores
  `{ fdash: { index, navigation?, backEntry?, shown? } }` (`history-entry.ts`): its position, the
  folder change it stands for (`{ loadId, tabId, from, to }`), a back entry's id, and the folder the
  address names (so a reload needs no lookup). Transitions return effects (`push`, `replace`,
  `go`, `runBack`, `undo`, `redo`). A `popstate` reports only the entry landed on, so moves are
  resolved by index: back entries above it are used (newest first), the folder changes between are
  undone or redone. Back entries removed while still the newest are gone back over; older ones
  stay and are skipped in the direction of travel. A folder change in the active tab ends the back entries (selection mode, the
  dialog it came from); one in another tab goes under them. While a move the app started is under way,
  changes wait in a queue.
- A tab whose kind says so (`TabKind.leaveCommand`: a viewer) is left by Back. `NavigationController` keeps one back entry for
  that, for whichever such tab is active: set when the user activates one, taken away when another tab is shown. After a reload the
  entry the browser still holds is taken over. A start sets none, and a Back press only when it closed
  a viewer and shows another one now, so they close one by one. Back on a locked viewer
  uses it up until the user activates a viewer again (`leave-entry.test.ts`). An entry
  set by Back itself has no click or key behind it, and a browser may then pass over the entry below it as well
  (Chrome's rule against pages that trap Back). `popped` uses only the back entry then and goes up again
  (`BackEntryRecord.unasked`), so no folder change is undone with it. Not checked by hand.
- `web-core/navigation/replay.ts`: `folderChanges` (a tab present before and after with another
  folder; switching, opening, closing and swapping change none) and `replayActions` (activate the
  tab, then its own `back`/`forward` when that holds the folder, else `navigate`; a closed tab or
  an earlier load's change replays in the active tab; a locked tab, and one that
  lists no folder, shows the tab of its panel that has the folder already, else opens a new one).
- `web-core/navigation/navigation-controller.ts`: `NavigationController` connects the timeline to
  the `NavigationHistory` port and the workspace store: records folder changes (not its own
  replays), keeps the address on the active folder (`replace`), opens the loaded address's folder
  in the active panel once (nothing when the active tab shows it already), and is the only source
  of back entries (`pushBackEntry`).
- Restoring the workspace (`workspace-layout.ts`): `App` builds the `WorkspaceStore` from the
  device's stored workspace (`WorkspaceStore.restored`) before it creates the controller, so the
  restore is the controller's starting state and makes no history entries; the loaded address's
  folder then opens in the active tab as before (a restored tab showing it already stays as it
  is). The bare page `/` names no folder and keeps the restored workspace (a reload of the roots
  overview, the app opened from its start page); `?path=/` opens the roots overview. Tab histories are not stored, and folder changes of earlier loads replay in the active tab
  (`replayActions`), so Back after a reload walks the browser's entries as before.
  `useWorkspacePersistence` hands every change to the store.
- `apps/web`: `infrastructure/browser-navigation-history.ts` implements the port
  (`Platform.history`); `features/shell/use-navigation.ts` creates the controller (in `App`) and
  runs it from `AppShell` with the selection back entry; `App` wraps the shell in ui-kit's
  `BackEntryProvider`, so ui-kit `Dialog`, `Sheet` and the dropdown `Menu` add a back entry while
  open (`useBackEntry`) and close on Back first. While the page is about to go (`beforeunload`) the adapter keeps a `go` back, because it
  would cancel the load; when the page stays after all, the next key or press finds it done; at a Back
  the timeline handles that first and the held `go` follows, as it may add the entry of a dialog that waited for it. Details that cover the list
  of a plugin's screen have such an entry too, while their tab is the active one (`BackEntry`); it is `unasked`, as often the plugin's answer
  opens them. When a reload leaves the browser on an entry whose dialog or details are gone, what lies there next uses it (`isLeftOver`),
  and over a folder the page goes back over it at once (`dropLeftOver`), so one Back is enough. A load that begins in the few
  milliseconds between a `go` and its `popstate` is still cancelled by the browser.

## Paths a person reads and types

The API, addresses, storage and cache keys carry the text form of ADR-0004 on every system. What a person reads,
edits and copies follows the style of the core's system, chosen once where the core is put together
(`start_core.rs`): `PathStyle` of the domain. A core on Windows says so in `GET /roots` (`windowsPaths`, with the
roots that have a drive letter); the web app takes its `PathStyle` (web-core `paths/`) from that
(`features/paths/path-style-context.tsx`), and whatever shows a path asks it. Keys and requests use
`formatPathText`. Only the core reads what is typed (`GET /fs/typed`); what it read then resolves like an address.

| Location                             | Text form              | Shown on Windows       |
| ------------------------------------ | ---------------------- | ---------------------- |
| A drive, or a configured root at one | `/c/Users/100%25.txt`  | `C:\Users\100%.txt`    |
| Its root                             | `/c`                   | `C:\`                  |
| A configured root                    | `/home/docs`           | `\home\docs`           |
| Inside an archive                    | `/c/a.zip//x.zip:/dir` | `\c\a.zip\\x.zip:\dir` |
| Roots overview                       | `/`                    | `\`                    |

A drive path holds names as they are (Windows names have no `\ / :`); a name that is not Unicode, or has one of
those, gives the backslashed text form instead, and a name with a `\` (an archive may hold one) the text form
itself. Read on Windows: a drive path in either case, with `\` or `/`, with a trailing separator, quoted, or after a
leading `\`; a text that starts with `/` is the text form, one that starts with a single `\` the text form with `\` for
`/`. Network paths (`\\server\share`) are refused. Both sides write the styles of
`rust/vectors/path-styles.json`. The breadcrumbs keep the leading separator (`\C:\Users`), which leads to the
choice of a drive.
