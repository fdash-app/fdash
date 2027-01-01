# Accessibility (M6 item 11)

Part of the [architecture overview](../architecture.md).

Target WCAG 2.2 AA (brief 11.10, `docs/progress/m6-accessibility.md`).

- **Focus indicator**: the ui-kit constants of `focus-ring.ts`, quiet, one pixel (owner decision 2027-01-01), shown only
  under `:focus-visible`. A control has `FOCUS_RING` (a ring in `--fd-focus-ring`, 3:1 on every surface, with a gap,
  `FOCUS_RING_GAP`, only on a control filled with the accent or danger colour), with an inset form for controls inside a
  tight row and an outlined form for list rows. A text field or list of choices turns its own border to that colour
  (`FOCUS_BORDER`; an invalid one doubles its danger edge). A menu item has its highlighted background and a thin inset
  outline in the calm `--fd-menu-focus` (`FOCUS_MENU_ITEM`). All keep a transparent or system outline in forced colours.
  `styling.test.ts` refuses `outline-none` elsewhere except in listed containers that draw their own focus.
  The browser also shows `:focus-visible` for a text field focused by a click, and for focus that a script moves after
  the last input was a key (Escape closing a submenu).
- **A text that fills its tab** has no ring, read or edited: the blinking cursor shows the focus in an edited one, and the
  active tab shows which side is active. The fields beside it keep theirs.
- **File list**: the cursor row is the list's focus indicator; drawn on fine input and, on any
  input, once a key was pressed in the focused listbox (`data-keyed`, `useKeyedFocus`). A selected row shows
  a check mark in place of its icon or thumbnail. An option's description reads its metadata
  (`apps/web/src/ui/row-description.ts`). The inline rename field lies over its row in a layer
  next to the listbox (`FileRowEditor`), never inside an option.
- **Tab strip**: the scrolling strip holds the tablist and, after it, New tab. Shift+F10 or the
  ContextMenu key opens the menu of the focused tab and of the path row (`menu-key.ts`).
- **Menus** give the focus back to where it was before they were opened, decided once in ui-kit `Menu`
  (`menu-return.ts`), not per menu. A press of the mouse or a finger moves the focus to what is pressed
  before the menu opens, so "before" is read as the press starts; a menu opened by a key returns to its
  focused opener (a tab, a button). When the earlier element was a file list, or is gone, the active
  panel's list takes the focus (a right click on a tab also activates it), so the arrows work at once.
  Something that took the focus by itself meanwhile (the field a chosen item opens) keeps it.
- **Jobs panel**: `CornerPanel` marks its panel `data-key-panel` and moves focus to its
  `[data-autofocus]` row only when opened by a key, giving focus back when it closes. The jobs
  list is a roving list (`useRovingRows`); the focused row's id flows back as `focusedJobId` into
  the command context, and the platform's focus kind `panel` lets the `jobs.` and `job.` commands
  run there while F-keys stay blocked (`key-press.ts`).
- **Keys**: Tab and Shift+Tab switch panels in a file list and in a viewer while `panel.focusOther` can run, and
  otherwise (one panel, a window of its own) keep their browser meaning (`PASS_WHEN_DISABLED`). In a viewer they do so
  wherever the focus is, as its kind asks for them (`tabKeys`), except in the rows "Find" and "Go to line" of the text viewer and "Find" of the PDF viewer, where Tab goes through their controls; in a plugin's page of its own they are the page's.
- **Buttons of a panel**: `panel.focusButtons` (Alt+F10, two panels only) puts the focus on the first button of the active
  panel, its first tab. The arrow keys, Home and End walk through its tabs, then its path row or viewer header; Enter
  or Space presses, Escape goes back to the list or page, Tab and Shift+Tab switch panels. The rows are marked in ui-kit
  (`button-rows.ts`), `button-walk.ts` listens only while the focus is on them, and the platform's focus kind is `buttons`.
  A menu or dialog opened from a button interrupts the walk, which goes on when it closes. Some desktops and tools may
  take Alt+F10 (GNOME, the NVIDIA overlay; from general knowledge, not tested); it can be changed in the shortcuts.
  A page's own toolbar is not part of the walk: the page has keys for it.
- **A text that is edited** (ui-kit `TextEditArea`, the platform's focus kind `edit`): Escape, function keys and chords with Alt alone
  reach the app, the rest is typing or the browser's, as are the keys of the text's menu (Shift+F10, ContextMenu). On Apple's
  keyboards Alt (Option) writes letters and moves by words, so only Escape and function keys reach the app there
  (`KeyEventLike.altWrites`). Tab writes a tab. Shift+Tab always leaves for the control before, which the
  `description` says, read by screen readers after the name. Alt+F10 leaves for the buttons of the panel, where there are two panels.
- **Sortable lists**: a click or tap on a handle opens `SortableMoveMenu`; dragging and keys stay.
- **Viewers**: the frame host learns that focus entered the iframe (`focusEntered`), and a page's
  `giveBackFocus` moves focus to the last button of the viewer's header, or to its heading where it has none (`focusFrameHeader`). The frame is elsewhere in the document than its header, so
  the slot stands for it in the Tab order (`FrameSlot`: a group with `aria-owns` that hands the focus to the page) and a guard on
  each side of the frame catches a focus that leaves it. The frame's name says the file and the viewer. A
  viewer is a region, not a modal dialog. The keys
  of the tab's kind come first (`tabKeys`), and commands on files are off, as a viewer lists none. A view that appears takes the focus only when nothing else has it
  (`focusIsFree`), so a viewer that opens late never takes it from a dialog. Its page gets the focus once it has
  started: a page that is loading would swallow the keys, Escape among them (`FrameDesk.focusPage`).
- **Keys of the built-in viewers**: with two panels Tab does not reach a page's toolbar, so its buttons have keys, which
  their tooltips name. Images: Page Up and Page Down (Left and Right while fitted), Home, End, `+`, `-`, `0` (fit), `1`
  (actual size). PDF: Left and Right, Home, End, `+`, `-`, `0`, and Ctrl+F for "Find" with the keys of the text viewer's. Retry, shown when a file could not be read, has no
  key: Escape and F3 open the file again. The text viewer: Home and End go to the ends of the file, Alt+Z switches word wrap, Alt+N line numbers, Alt+O Follow, Ctrl+F opens "Find" (Enter next, Shift+Enter previous, Alt+C match case), Ctrl+G "Go to line"; its own scrollbar for large files is no tab stop, as a browser's is none.
- **Motion and zoom**: every transition or animation has a `motion-reduce:` partner
  (`styling.test.ts`); touch areas that pan add `touch-pinch-zoom`.
- **Targets** (WCAG 2.5.8, 24 × 24 px or enough space): with a finger a bar's controls are hit over 44 px, those of a line (path row, the header of a tab,
  status line, and on a tablet the column titles and the function keys) over the line's 30 px, 29 of them for its buttons. With a mouse a line has 22 px, 21 of them for its buttons. The status line's buttons are
  24 px high all the same: their transparent top border reaches over what is above them (`--fd-line-reach`), which nobody sees.
  **Not met with a mouse:** the path row's crumbs and icons and the titles of a list's columns (21 px, with targets right below), and a
  function key that stands under the jobs button (in windows narrower than about 1180 px). The axe scan passes, as it leaves
  controls outside the Tab order undecided and finds the first key in it with free room above. The owner accepted
  that ([OQ-20](../progress/open-questions.md), 2026-12-27).
  **Not met by choice:** with the setting "Size of items: Smallest" (owner decision 2026-12-30) the rows of the file
  lists are 18 px high with a mouse. It is the user's own choice, and the default (28 px) meets it; with a finger the
  setting changes nothing. The inline rename field there is as high as the row inside its frame, which covers one pixel
  of the names above and below (20 px in all).
- **Title and overlay**: `useDocumentTitle` sets "folder - fdash" through `Platform.showFolderInTitle` (the app part is the page's own title); the
  restart overlay is a modal dialog that holds the focus.
