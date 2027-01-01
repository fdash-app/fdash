import { type PointerEvent, type Ref, useCallback, useEffect, useId, useRef } from "react";
import { NO_BROWSER_MENU } from "./browser-menu-guard.ts";
import { Button } from "./button.tsx";
import { cn } from "./cn.ts";
import { listMetrics } from "./density.ts";
import {
  COLUMN_TITLE,
  columnsTemplate,
  DETAILS_COLUMNS,
  type FileListRow,
  FileRow,
  FileRowEditor,
  ROW_PAD,
  type RowClick,
  type ShownColumn,
  sameColumns,
} from "./file-row.tsx";
import { focusIsFree } from "./focus-return.ts";
import type { InlineNameEditorProps } from "./inline-name-editor.tsx";
import { useKeyedFocus } from "./keyed-focus.ts";
import { LINE } from "./line.ts";
import { type ListPlaceOptions, useListPlace } from "./list-place.ts";
import { FILE_LIST_MARK, FOCUS_HOME_MARK } from "./menu-return.ts";
import { useRowSlots } from "./row-slots.ts";
import { useRowWindow } from "./row-window.ts";
import { useDensity, useInputDensity, useItemSize } from "./ui-root.tsx";
import { useScrollbarWidth } from "./use-scrollbar-width.ts";
import { useByWidth } from "./use-width.ts";

export type { FileListRow, ShownColumn } from "./file-row.tsx";

/**
 * A mouse or pen button in the list (fingers have their own gestures): pressed, moved while held,
 * released, or cancelled by the browser. `index` is the row under the pointer, `null` below the
 * rows or outside the list; positions are viewport pixels, `time` the event's time stamp.
 */
export interface ListPointerEvent {
  readonly phase: "down" | "move" | "up" | "cancel";
  readonly index: number | null;
  readonly button: number;
  /** Ctrl (or Command on macOS) was held. */
  readonly ctrl: boolean;
  readonly x: number;
  readonly y: number;
  readonly time: number;
}

/** One row as the list shows it; texts are already formatted and translated. */
export type FileListColumn = "name" | "ext" | "size" | "mtime";

/**
 * `details`: one row per entry with columns and a sortable header (desktop); `compact`: type icon and
 * name, date and size on a smaller second line, no header (brief 11.7 item 11). Row heights come
 * from the input, density and size of items of the `UiRoot` (`density.ts`).
 */
export type FileListVariant = "details" | "compact";

/** A name edited in its row (an inline rename): the row and the editor's props. */
export interface FileListEditor extends InlineNameEditorProps {
  readonly index: number;
}

export interface FileListProps {
  /** Accessible name of the list, e.g. "Files in Movies". */
  readonly label: string;
  readonly count: number;
  /** One row, asked for as it is drawn, so a folder of any size costs only the rows in view. */
  readonly rowAt: (index: number) => FileListRow | undefined;
  /**
   * What changes while the list is shown (selection, thumbnails, plugins' cells), put on a row as it is
   * drawn. It is called for the drawn rows only, so such a change costs the same in a folder of any size.
   */
  readonly drawnRow?: (row: FileListRow, index: number) => FileListRow;
  /** Index of the row under the cursor; -1 when there is none. */
  readonly cursorIndex: number;
  /** Changes whenever a key asks for the cursor: it comes into view then, also where it stays (Home on the first row). */
  readonly cursorAsked: number;
  /** The id the cursor is meant for: while that row is gone, `cursorIndex` is the one that stands in for it. */
  readonly cursorFor?: string | undefined;
  /**
   * Whether the list belongs to the active panel: its cursor is drawn as the active one, whether
   * or not the list has keyboard focus at the moment (Total Commander style; no frame).
   */
  readonly active: boolean;
  readonly columns: Readonly<Record<FileListColumn, string>>;
  /**
   * Which columns stand beside the Name in the details variant when the list is so wide, in the order they are drawn; the
   * rows are drawn again only when that changes. `extra` entries are the first of `extraColumns`.
   */
  readonly columnsAt: (widthInRem: number | undefined) => readonly ShownColumn[];
  readonly sort: { readonly key: FileListColumn; readonly dir: "asc" | "desc" };
  /** Changes whenever the list should take keyboard focus; an inactive one leaves it. */
  readonly focusToken: number;
  readonly onRowClick: (index: number, click: RowClick) => void;
  readonly onRowOpen: (index: number) => void;
  readonly onSortClick: (column: FileListColumn) => void;
  readonly onFocus: () => void;
  /** Rows visible at once, for PageUp and PageDown. */
  readonly onPageSize: (rows: number) => void;
  readonly variant?: FileListVariant;
  /**
   * A pointer went down in the list: on row `index`, or on no row (`null`: blank space, the
   * header). The row a long-press or a drag starts from; `null` means none.
   */
  readonly onRowPress?: (index: number | null) => void;
  /**
   * Mouse and pen buttons (owner decision 2026-12-20): what they do is the app's mouse policy.
   * Clicks and double clicks still arrive through `onRowClick` and `onRowOpen`.
   */
  readonly onListPointer?: (event: ListPointerEvent) => void;
  /** The row a drop would go into while something is dragged over it (framed and tinted); -1: none. */
  readonly dropIndex?: number;
  /** Receives the scrolling element (the app reads whether it is at its top, for pull to refresh). */
  readonly viewportRef?: Ref<HTMLDivElement>;
  /**
   * Columns after the fixed ones in the details variant (a plugin's), not sortable; each row's
   * `extra` holds their texts. The compact variant does not show them.
   */
  readonly extraColumns?: readonly { readonly id: string; readonly label: string }[];
  /** The rows rendered now (`first` to `last`, exclusive), as they change with scrolling. */
  readonly onVisibleRange?: (first: number, last: number) => void;
  /**
   * A row whose name is edited in place; the editor holds the focus. When it ends and the focus
   * went nowhere else, the list takes it back.
   */
  readonly editor?: FileListEditor | undefined;
  /** Which list this is and where places are kept, so it comes back to where it was scrolled to. */
  readonly place?: ListPlaceOptions;
}

/**
 * The file list of a tab (brief 11.6, 11.7, 11.8, 11.10): a listbox whose options are the entries.
 * Focus stays on the listbox and `aria-activedescendant` names the cursor row, so the cursor works
 * with virtualised rows that come and go. Selection is `aria-selected`. Only visible rows are in
 * the DOM, so 10,000 entries scroll smoothly, and rows that come are drawn in the elements of rows that went
 * away (`row-slots.ts`): what a row remembers of its file needs a `key` of the file. Keys are handled by the app's keymap, not here.
 */
export function FileList(props: FileListProps) {
  const { count, rowAt, cursorIndex } = props;
  const twoLine = props.variant === "compact";
  const metrics = listMetrics(useInputDensity(), useDensity(), useItemSize());
  const rowHeight = twoLine ? metrics.twoLineRowHeight : metrics.rowHeight;
  const id = useId();
  const viewport = useRef<HTMLDivElement>(null);
  const { viewportRef } = props;
  const setViewport = useCallback(
    (element: HTMLDivElement | null) => {
      viewport.current = element;
      if (typeof viewportRef === "function") viewportRef(element);
      else if (viewportRef !== undefined && viewportRef !== null) viewportRef.current = element;
    },
    [viewportRef],
  );
  // The row a pointer went down on, until the press reaches the list itself (it bubbles there).
  const pressedRow = useRef<number | null>(null);
  const shown = useByWidth(viewport, props.columnsAt, sameColumns);
  const scrollbarWidth = useScrollbarWidth(viewport);
  const rowWindow = useRowWindow({ viewport, rowHeight, count, cursorIndex });
  const { scroll, height, pageRows, first, last, rendered } = rowWindow;
  const { onPageSize } = props;
  useEffect(() => onPageSize(pageRows), [pageRows, onPageSize]);

  const loaded = count > 0;
  const { place, cursorAsked, cursorFor } = props;
  const rowIdAt = (index: number) => rowAt(index)?.id;
  useListPlace({ scroll, place, loaded, rowIdAt, cursorIndex, cursorFor, cursorAsked, height, rowHeight });

  const { focusToken, active } = props;
  const requested = useRef(false);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new token asks for the focus; `active` only counts then.
  useEffect(() => {
    const element = viewport.current;
    if (element === null) return;
    // A list that appears (its tab replaced a tab of another kind) leaves the focus to who has it.
    const appears = !requested.current;
    requested.current = true;
    // Asked for while its panel was active, which it is no more: two panels would take the focus from each other without end.
    if (focusToken === 0 || !active) return;
    if (!appears || focusIsFree(element)) element.focus({ preventScroll: true });
  }, [focusToken]);

  const editing = props.editor !== undefined;
  const wasEditing = useRef(false);
  useEffect(() => {
    const element = viewport.current;
    if (wasEditing.current && !editing && element !== null) {
      const focused = element.ownerDocument.activeElement;
      if (focused === null || focused === element.ownerDocument.body) element.focus({ preventScroll: true });
    }
    wasEditing.current = editing;
  }, [editing]);

  // The row pressed last: a click, a second one, a drag or a finger still on it belongs to its element. With two fingers
  // only the row of the second one is held; no gesture of the list has two.
  const heldRow = useRef<string | undefined>(undefined);
  const rows = rendered.flatMap((index) => {
    const row = rowAt(index);
    return row === undefined ? [] : [{ index, row }];
  });
  const slots = useRowSlots(
    rows.map(({ row }) => row.id),
    heldRow,
  );

  const { onVisibleRange } = props;
  useEffect(() => {
    onVisibleRange?.(first, last);
  }, [first, last, onVisibleRange]);
  const rowId = (index: number) => `${id}-row-${index}`;
  const hasCursor = cursorIndex >= 0 && cursorIndex < count;
  const { editor } = props;
  const editorRow = editor === undefined ? undefined : rowAt(editor.index);
  const cursor = props.active ? "active" : "inactive";
  const { onListPointer } = props;
  const keyed = useKeyedFocus();
  const pointer = (phase: ListPointerEvent["phase"]) => (event: PointerEvent<HTMLDivElement>) => {
    if (onListPointer === undefined || event.pointerType === "touch") return;
    if (phase === "move" && event.buttons === 0) return;
    const element = event.currentTarget;
    if (phase === "down") {
      // The middle button would start the browser's autoscroll; a held right button keeps
      // reporting moves and its release even outside the list.
      if (event.button === 1) event.preventDefault();
      if (event.button === 2) element.setPointerCapture?.(event.pointerId);
    }
    const box = element.getBoundingClientRect();
    const inside = event.clientY >= box.top && event.clientY < box.bottom;
    const at = Math.floor((event.clientY - box.top + scroll.offset()) / rowHeight);
    onListPointer({
      phase,
      index: inside && at >= 0 && at < count ? at : null,
      button: event.button,
      ctrl: event.ctrlKey || event.metaKey,
      x: event.clientX,
      y: event.clientY,
      time: event.timeStamp,
    });
  };

  return (
    <div
      className="grid min-h-0 min-w-0 grid-cols-[minmax(0,1fr)] grid-rows-[auto_minmax(0,1fr)]"
      style={{ "--list-columns": columnsTemplate(shown) }}
      onPointerDown={() => {
        props.onRowPress?.(pressedRow.current);
        pressedRow.current = null;
      }}
      // The browser's context menu never opens over a file list (owner decision 2026-12-20).
      {...NO_BROWSER_MENU}
    >
      {twoLine ? <div /> : <ListHeader {...props} shown={shown} scrollbarWidth={scrollbarWidth} />}
      {/* The listbox and, over it, an inline rename's field, which may not sit inside an option. */}
      <div
        className="relative grid min-h-0 grid-cols-[minmax(0,1fr)] grid-rows-[minmax(0,1fr)]"
        style={{ "--row-height": `${rowHeight}px` }}
      >
        <div
          ref={setViewport}
          role="listbox"
          aria-label={props.label}
          aria-multiselectable="true"
          aria-activedescendant={hasCursor ? rowId(cursorIndex) : undefined}
          tabIndex={0}
          {...keyed.props}
          {...{ [FILE_LIST_MARK]: "", ...(props.active ? { [FOCUS_HOME_MARK]: "" } : {}) }}
          className="group/list min-h-0 touch-pan-y touch-pinch-zoom overflow-x-hidden overflow-y-auto overscroll-y-contain bg-list-bg outline-none"
          style={{ "--list-height": `${rowWindow.listHeight}px` }}
          onFocus={props.onFocus}
          onScroll={rowWindow.onScroll}
          onScrollEnd={rowWindow.onScrollEnd}
          onPointerDown={pointer("down")}
          onPointerMove={pointer("move")}
          onPointerUp={pointer("up")}
          onPointerCancel={pointer("cancel")}
        >
          <div className={cn("relative h-(--list-height)", rowWindow.isScaled && "overflow-clip")}>
            {rows.map(({ index, row }) => {
              return (
                <FileRow
                  key={slots.get(row.id)}
                  id={rowId(index)}
                  row={props.drawnRow?.(row, index) ?? row}
                  index={index}
                  top={rowWindow.topOf(index)}
                  count={count}
                  twoLine={twoLine}
                  columns={shown}
                  cursor={index === cursorIndex ? cursor : "none"}
                  dropTarget={index === props.dropIndex}
                  onClick={props.onRowClick}
                  onOpen={props.onRowOpen}
                  onPress={(pressed) => {
                    pressedRow.current = pressed;
                    heldRow.current = row.id;
                  }}
                />
              );
            })}
          </div>
        </div>
        {editor === undefined || editorRow === undefined ? null : (
          <div className="pointer-events-none absolute inset-0 overflow-hidden">
            <FileRowEditor
              row={props.drawnRow?.(editorRow, editor.index) ?? editorRow}
              top={editor.index * rowHeight - rowWindow.offset}
              twoLine={twoLine}
              columns={shown}
              editor={editor}
            />
          </div>
        )}
      </div>
    </div>
  );
}

/**
 * The sortable column header of the details list. It clips its buttons' finger-sized reach, so a tap above it is the
 * path row's and one below it the first row's.
 */
function ListHeader(
  props: FileListProps & { readonly shown: readonly ShownColumn[]; readonly scrollbarWidth: number },
) {
  const columns = (Object.keys(props.columns) as FileListColumn[]).filter(
    (column) => column === "name" || props.shown.some(({ id }) => id === column),
  );
  const extras = props.extraColumns?.slice(0, props.shown.filter(({ id }) => id === "extra").length);
  return (
    // The list's scrollbar narrows its rows: the titles keep its width free.
    <div
      className={cn(LINE, "overflow-y-clip border-b border-border bg-columns-bg pr-(--list-scrollbar)")}
      style={{ "--list-scrollbar": `${props.scrollbarWidth}px` }}
    >
      <div className={cn(DETAILS_COLUMNS, ROW_PAD, "h-full")}>
        {columns.map((column) => {
          const sorted = props.sort.key === column;
          // A right aligned column ends with its title, where its cells end; the arrow stands before it.
          const right = column === "size";
          return (
            <Button
              key={column}
              variant="ghost"
              tabIndex={-1}
              aria-pressed={sorted}
              onClick={() => props.onSortClick(column)}
              className={cn(
                COLUMN_TITLE,
                right ? "justify-end" : "justify-start",
                "rounded-none border-0 text-muted-fg hover:bg-columns-hover-bg",
                sorted && "text-columns-sort-fg",
              )}
            >
              <span className={cn("flex min-w-0 gap-1", right && "flex-row-reverse")}>
                <span className="truncate">{props.columns[column]}</span>
                {sorted ? <span>{props.sort.dir === "asc" ? " ▲" : " ▼"}</span> : null}
              </span>
            </Button>
          );
        })}
        {extras?.map((column) => (
          <span key={column.id} className={cn(COLUMN_TITLE, "truncate text-muted-fg")}>
            {column.label}
          </span>
        ))}
      </div>
    </div>
  );
}
