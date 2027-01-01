import { Fragment, type MouseEvent, type ReactNode } from "react";
import { cn } from "./cn.ts";
import { cursorState, type RowCursor } from "./cursor-state.ts";
import { type FileIconType, FileTypeIcon } from "./file-type-icon.tsx";
import { Icon } from "./icons.tsx";
import { InlineNameEditor, type InlineNameEditorProps } from "./inline-name-editor.tsx";
import { LinkMarked } from "./link-mark.tsx";
import { accessibleNameOf, NameText } from "./name-text.tsx";

/**
 * What a row draws in place of its type icon (a row decoration a feature module contributes, such
 * as a picture of the file): it gets the icon it replaces, to show while it has nothing better or
 * when it fails, and the icon's size classes. Decorative, like the icon.
 */
export type RowLeading = (icon: ReactNode, className: string | undefined) => ReactNode;

/** How a click was made: a finger taps, a mouse or pen clicks (brief 11.3: per event). */
/** One entry of a file list, formatted for display. */
export interface FileListRow {
  /** Stable id of the entry (unique in the list). */
  readonly id: string;
  readonly name: string;
  /** Describes the row, drawn after its name (`NameText`), e.g. the volume name of a drive. */
  readonly secondary?: string | undefined;
  readonly ext: string;
  /** The name without `ext`, drawn instead of the whole one while the list shows the column of extensions. */
  readonly nameBeforeExt?: string;
  readonly size: string;
  readonly modified: string;
  readonly kind: "root" | "parent" | "directory" | "file" | "symlink" | "other";
  /** The type icon of the row: the core's kind of item. */
  readonly icon: FileIconType;
  /** A file type's own icon from its plugin (sanitised SVG, drawn as a mask; OQ-7). */
  readonly iconSvg?: string;
  /** A link that leads somewhere: its icon, that of what it leads to, carries the link mark. */
  readonly isLink?: boolean;
  /** Drawn in place of the type icon ({@link RowLeading}); the icon when absent. */
  readonly leading?: RowLeading;
  /** Direct children of a folder, formatted; shown as "(N)" on a two-line row. Absent: unknown. */
  readonly count?: string;
  readonly selected: boolean;
  readonly hidden: boolean;
  /** Texts of the list's extra columns (`FileListProps.extraColumns`), in their order. */
  readonly extra?: readonly string[];
  /** Read out after the name, e.g. "read-only" for a root. */
  readonly description?: string;
  /** The accessible name when it is not the visible name (the parent row: `..` is "Parent folder"). */
  readonly label?: string;
  /** A two-line row's second line when it shows no date or size (the parent row's "Parent folder"). */
  readonly note?: string;
}

export type ClickPointer = "touch" | "mouse" | "pen";

/** What a click on a row carried: modifier keys, the pointer, and whether it hit the type icon. */
export interface RowClick {
  readonly toggle: boolean;
  readonly range: boolean;
  readonly pointer: ClickPointer;
  /** The click hit the row's type icon (two-line rows): it toggles the selection (brief 11.7 item 5). */
  readonly icon: boolean;
}

/** A column after the Name: one of the fixed ones, or `extra`, the next of the list's extra columns. */
export interface ShownColumn {
  readonly id: "ext" | "size" | "mtime" | "extra";
  readonly widthInRem: number;
}

/** The grid of the Name and these columns; the Name takes what is left. */
export function columnsTemplate(columns: readonly ShownColumn[]): string {
  return ["minmax(0, 1fr)", ...columns.map(({ widthInRem }) => `${widthInRem}rem`)].join(" ");
}

export function sameColumns(one: readonly ShownColumn[], other: readonly ShownColumn[]): boolean {
  return columnsTemplate(one) === columnsTemplate(other) && one.every(({ id }, at) => id === other[at]?.id);
}

/** The details grid of the header and the rows: `--list-columns` is set by the list. */
export const DETAILS_COLUMNS = "grid grid-cols-(--list-columns) items-center";

/** The room a details row keeps at its sides, which the header of the columns keeps too. */
export const ROW_PAD = "px-2";

/** The room a cell keeps after its text. */
const CELL = "min-w-0 truncate pr-2";

/**
 * A column's title over its cells: its text has the room of theirs (`CELL`), and its hover background reaches half of
 * the gap between two columns to either side of that.
 */
export const COLUMN_TITLE = "min-w-0 -ml-1 mr-1 px-1";

/** A row of the details list: its columns, with text as large as the size of items says. */
const DETAILS_ROW = cn(DETAILS_COLUMNS, ROW_PAD, "text-item leading-(--fd-item-line-height)");

export interface FileRowProps {
  readonly id: string;
  readonly row: FileListRow;
  readonly index: number;
  /** Offset from the top of the list in pixels (virtualised rows are positioned, not flowed). */
  readonly top: number;
  readonly count: number;
  readonly twoLine: boolean;
  /** The columns beside the Name of a details row. */
  readonly columns: readonly ShownColumn[];
  /** Whether the cursor is on this row, in the active panel's list or in another one. */
  readonly cursor: RowCursor;
  /** A drop would go into this row's folder (it is under dragged items). */
  readonly dropTarget?: boolean;
  readonly onClick: (index: number, click: RowClick) => void;
  readonly onOpen: (index: number) => void;
  readonly onPress: (index: number) => void;
}

/**
 * One option of the file list. Details rows (desktop) show columns and a selected row in the
 * selection colour (text colour only, never bold, Total Commander style). Two-line rows (phone)
 * show the type icon, the name, the date and size below it and a folder's child count on the
 * right; selected rows get a background. The type icon of a two-line row is a target of its own,
 * as tall as the row and wider than the icon. In both, the cursor is a pale fill with a thin
 * outline in the active panel and a dashed outline in the other one; a selected row keeps its
 * text colour under it (`cursorState`).
 */
export function FileRow({
  id,
  row,
  index,
  top,
  count,
  twoLine,
  columns,
  cursor,
  dropTarget = false,
  onClick,
  onOpen,
  onPress,
}: FileRowProps) {
  const click = (icon: boolean) => (event: MouseEvent) => {
    if (icon) event.stopPropagation();
    onClick(index, {
      toggle: event.ctrlKey || event.metaKey,
      range: event.shiftKey,
      pointer: pointerOf(event),
      icon,
    });
  };
  return (
    // biome-ignore lint/a11y/useFocusableInteractive: options of an aria-activedescendant listbox are not focusable themselves; the listbox holds focus.
    // biome-ignore lint/a11y/useKeyWithClickEvents: keys reach the list through the app keymap on the focused listbox.
    <div
      id={id}
      role="option"
      aria-selected={row.selected}
      aria-setsize={count}
      aria-posinset={index + 1}
      aria-label={row.label ?? accessibleNameOf(row.name, row.secondary)}
      aria-description={row.description}
      data-cursor={cursor === "none" ? undefined : cursor}
      className={cn(
        "absolute inset-x-0 top-(--row-top) h-(--row-height) cursor-default select-none [-webkit-touch-callout:none]",
        twoLine ? "flex items-center pr-3" : DETAILS_ROW,
        row.hidden && "text-hidden-fg",
        twoLine ? row.selected && "bg-selected-bg" : row.selected && "text-selected-fg",
        // The drop frame replaces the cursor's look while it lasts (the cursor's `fine:` utilities would win).
        dropTarget
          ? "bg-drop-bg outline-2 -outline-offset-2 outline-solid outline-drop-outline"
          : cursorState(cursor),
      )}
      style={{ "--row-top": `${top}px` }}
      onClick={click(false)}
      onDoubleClick={() => onOpen(index)}
      onPointerDown={() => onPress(index)}
    >
      {twoLine ? (
        <TwoLineContent row={row} editor={undefined} onIconClick={click(true)} />
      ) : (
        <DetailsContent row={row} columns={columns} editor={undefined} />
      )}
      {/* Marks the row a drop would go into, for tests: the frame itself is only a style. */}
      {dropTarget ? <span data-testid="drop-target-row" className="hidden" /> : null}
    </div>
  );
}

/**
 * The inline rename's field over a row (m6-accessibility item 12): a text field may not sit inside
 * an option, so the list draws it outside the listbox, laid out as the row is (its other parts
 * invisible) so the field covers the row's name. Its message reaches over the rows below.
 */
export function FileRowEditor({
  row,
  top,
  twoLine,
  columns,
  editor,
}: {
  readonly row: FileListRow;
  /** The row's offset from the top of the visible part of the list, in pixels. */
  readonly top: number;
  readonly twoLine: boolean;
  readonly columns: readonly ShownColumn[];
  readonly editor: InlineNameEditorProps;
}) {
  return (
    <div
      className={cn(
        "invisible pointer-events-none absolute inset-x-0 top-(--row-top) z-10 h-(--row-height)",
        twoLine
          ? "flex items-center pr-3"
          : cn(DETAILS_ROW, "[--fd-name-field-height:var(--fd-item-field-height)]"),
      )}
      style={{ "--row-top": `${top}px` }}
    >
      {twoLine ? (
        <TwoLineContent row={row} editor={editor} onIconClick={() => undefined} />
      ) : (
        <DetailsContent row={row} columns={columns} editor={editor} />
      )}
    </div>
  );
}

/**
 * The row's type icon, or what its decoration draws in its place; a selected row shows a check
 * mark instead (owner decision 2026-12-23, m6-accessibility item 3), so the selection is not told
 * by colour alone. Decorative like the icon: the option's `aria-selected` carries the state.
 * A hidden row's icon is pale; the check mark never is.
 */
function RowIcon({ row, className }: { readonly row: FileListRow; readonly className?: string }) {
  const icon = <PlainRowIcon row={row} {...(className === undefined ? {} : { className })} />;
  return row.isLink === true ? <LinkMarked>{icon}</LinkMarked> : icon;
}

function PlainRowIcon({ row, className }: { readonly row: FileListRow; readonly className?: string }) {
  if (row.selected) {
    return (
      <span
        data-testid="row-selected-mark"
        className={cn("inline-flex shrink-0 text-selected-mark", className ?? "size-row-icon")}
      >
        <Icon name="rowSelected" className="size-full" />
      </span>
    );
  }
  const props = row.iconSvg === undefined ? { type: row.icon } : { type: row.icon, svg: row.iconSvg };
  const icon = <FileTypeIcon {...props} {...(className === undefined ? {} : { className })} />;
  // A list draws other rows in the same elements: what a decoration remembers is of one file.
  const drawn =
    row.leading === undefined ? icon : <Fragment key={row.id}>{row.leading(icon, className)}</Fragment>;
  return row.hidden ? (
    <span data-testid="row-hidden-icon" className="flex shrink-0 opacity-(--fd-hidden-icon-opacity)">
      {drawn}
    </span>
  ) : (
    drawn
  );
}

function DetailsContent({
  row,
  columns,
  editor,
}: {
  readonly row: FileListRow;
  readonly columns: readonly ShownColumn[];
  readonly editor: InlineNameEditorProps | undefined;
}) {
  const hasExt = columns.some(({ id }) => id === "ext");
  const name = hasExt ? (row.nameBeforeExt ?? row.name) : row.name;
  return (
    <>
      {/* The name cell does not clip, its text cuts itself: so a link's mark can reach beside its icon and an editor's
          message below the row. */}
      <span className="flex min-w-0 items-center gap-1.5 pr-2">
        {/* The file type icon, as in the two-line rows, at the size of the compact rows. */}
        <RowIcon row={row} className="size-(--fd-icon-size) shrink-0" />
        {editor === undefined ? (
          <NameText text={name} secondary={row.secondary} />
        ) : (
          <span className="pointer-events-auto visible flex min-w-0 flex-1">
            <InlineNameEditor {...editor} />
          </span>
        )}
      </span>
      {columns.map(({ id }, at) => {
        // The extra columns come last; a cell follows its column by position.
        const extra = at - columns.findIndex((column) => column.id === "extra");
        return (
          // biome-ignore lint/suspicious/noArrayIndexKey: a cell is its place in the row.
          <span key={at} className={cn(CELL, id === "size" && "text-right")}>
            {id === "ext"
              ? row.ext
              : id === "size"
                ? row.size
                : id === "mtime"
                  ? row.modified
                  : row.extra?.[extra]}
          </span>
        );
      })}
    </>
  );
}

function TwoLineContent({
  row,
  editor,
  onIconClick,
}: {
  readonly row: FileListRow;
  readonly editor: InlineNameEditorProps | undefined;
  readonly onIconClick: (event: MouseEvent) => void;
}) {
  const meta = [row.modified, row.size].filter((part) => part !== "").join(" | ") || (row.note ?? "");
  return (
    <>
      <IconTarget onClick={onIconClick}>
        <RowIcon row={row} />
      </IconTarget>
      <span className="grid min-w-0 flex-1 leading-snug">
        {editor === undefined ? (
          <NameText text={row.name} secondary={row.secondary} className="text-name" />
        ) : (
          <span className="pointer-events-auto visible flex min-w-0 text-name">
            <InlineNameEditor {...editor} />
          </span>
        )}
        {meta === "" ? null : (
          <span className={cn("truncate text-meta", row.hidden ? "text-hidden-muted-fg" : "text-muted-fg")}>
            {meta}
          </span>
        )}
      </span>
      {row.count === undefined ? null : (
        <span
          className={cn("shrink-0 pl-2 text-meta", row.hidden ? "text-hidden-muted-fg" : "text-muted-fg")}
        >
          ({row.count})
        </span>
      )}
    </>
  );
}

/** The icon's own target: the row's full height, `--fd-row-icon-hit` wide. */
function IconTarget({
  onClick,
  children,
}: {
  readonly onClick: (event: MouseEvent) => void;
  readonly children: ReactNode;
}) {
  return (
    // biome-ignore lint/a11y/useKeyWithClickEvents: the keyboard selects with Space and Insert through the app keymap; this is the touch shortcut.
    // biome-ignore lint/a11y/noStaticElementInteractions: an option's content is presentational; the option is the accessible element.
    <span
      data-testid="row-icon"
      className="flex h-full w-row-icon-hit shrink-0 items-center justify-center"
      onClick={onClick}
      // Two quick taps on the icon toggle twice; they never open the row.
      onDoubleClick={(event: MouseEvent) => event.stopPropagation()}
    >
      {children}
    </span>
  );
}

/**
 * The index of the file list row holding `element` (a hit test during a drag), or `null` outside
 * every row. Rows know their place in the whole list (`aria-posinset`), virtualised or not.
 */
export function fileListRowAt(element: Element | null): number | null {
  const option = element?.closest('[role="option"]');
  const position = Number(option?.getAttribute("aria-posinset"));
  return Number.isInteger(position) && position > 0 ? position - 1 : null;
}

/**
 * The scrolling list of the file list inside `container`, which a drag scrolls near its top and
 * bottom edges; `null` when there is none.
 */
export function fileListViewportIn(container: Element): HTMLElement | null {
  return container.querySelector<HTMLElement>('[role="listbox"]');
}

/** A click's pointer: browsers send clicks as `PointerEvent`s with `pointerType`; others are a mouse. */
function pointerOf(event: MouseEvent): ClickPointer {
  const native = event.nativeEvent;
  const type = "pointerType" in native ? native.pointerType : undefined;
  return type === "touch" || type === "pen" ? type : "mouse";
}
