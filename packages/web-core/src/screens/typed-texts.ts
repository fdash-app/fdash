import { SCREEN_LIMITS } from "@fdash-app/contracts";
import { elementOf, labelOf, type ScreenDescription } from "./description.ts";
import {
  cellKey,
  type Draft,
  type DraftProblem,
  type DraftValue,
  type ScreenCellPlace,
  textProblem,
} from "./drafts.ts";
import { detailsPlaces, isSameField } from "./field-places.ts";
import { Latest } from "./latest.ts";
import type { ScreenNews } from "./notices.ts";
import type { Unnumbered } from "./outbox.ts";
import type { ShownFile } from "./shown-file.ts";
import { knownRow } from "./table-view.ts";
import type { Unstored } from "./unstored.ts";

/**
 * The texts the user typed, until the plugin has answered them (docs/architecture/described-screens-notation.md "Who owns a typed
 * text"): one of a field is on the way at a time, and the newest is kept back meanwhile.
 */
export class TypedTexts {
  readonly #say: (message: Unnumbered) => number;
  readonly #shownFile: ShownFile;
  readonly #tell: (news: ScreenNews) => void;
  /** `seen`: the drawing it was typed into, as the plugin takes it only for what stood there then. */
  readonly #changes = new Latest<{ readonly draft: Draft; readonly seen: number }>();
  /**
   * The drawing in which a text was begun, until it is answered; of a refused one the last that says so. Who goes on typing adds to
   * what was meant for that one: in a viewer the same field may be about another file by now.
   */
  readonly #begun = new Map<string, number>();
  readonly #returned = new Set<string>();
  #drafts: ReadonlyMap<string, Draft> = new Map();
  /** The last message with something typed. */
  #saidAt = 0;

  constructor(say: (message: Unnumbered) => number, shownFile: ShownFile, tell: (news: ScreenNews) => void) {
    this.#say = say;
    this.#shownFile = shownFile;
    this.#tell = tell;
  }

  /** What stands in fields and cells instead of the plugin's value. */
  get drafts(): ReadonlyMap<string, Draft> {
    return this.#drafts;
  }

  /** Something waits for an answer. */
  get isBusy(): boolean {
    return this.#changes.isBusy;
  }

  typeInField(
    screen: ScreenDescription,
    id: string,
    value: DraftValue,
    { caret, seen = screen.version }: { readonly caret?: number | undefined; readonly seen?: number } = {},
  ): void {
    const element = screen.elements.get(id);
    if (element === undefined) return;
    const isText = element.type === "textField" && typeof value === "string";
    const problem = isText ? textProblem(element, value, SCREEN_LIMITS.text) : undefined;
    this.#type(id, { value, ...withProblem(problem), ...(caret === undefined ? {} : { caret }) }, seen);
  }

  typeInCell(screen: ScreenDescription, cell: ScreenCellPlace, value: string, seen = screen.version): void {
    const columns = elementOf(screen, cell.table, "table")?.columns;
    const column = columns?.find(({ key }) => key === cell.column);
    const problem = column === undefined ? undefined : textProblem(column, value, SCREEN_LIMITS.label);
    this.#type(cellKey(cell), { cell, value, ...withProblem(problem) }, seen);
  }

  /** The drawing that something done to a field is of, such as Enter: the one in which its text was begun. */
  seenFor(id: string, seen: number): number {
    return Math.min(seen, this.#begun.get(id) ?? seen);
  }

  /** Into a field or a cell. */
  typeAt(
    screen: ScreenDescription,
    {
      at,
      value,
      seen,
    }: { readonly at: string | ScreenCellPlace; readonly value: DraftValue; readonly seen: number },
  ): void {
    if (typeof at === "string") this.typeInField(screen, at, value, { seen });
    else this.typeInCell(screen, at, String(value), seen);
  }

  /** What was kept back goes now, before something that builds on it. Answers the number of the last message with something typed. */
  sendHeld(): number {
    for (const [key, change] of this.#changes.flush()) this.#send(key, change);
    return this.#saidAt;
  }

  /** The plugin has answered all messages up to `answers` and describes `screen`. */
  answered(answers: number, before: ScreenDescription, screen: ScreenDescription): void {
    const drafts = new Map(this.#drafts);
    const forget = (key: string) => {
      drafts.delete(key);
      this.#returned.delete(key);
      this.#changes.forget(key);
      this.#begun.delete(key);
    };
    // What only stood in a field of the file before: a refused text, or one that could not be sent.
    const leave = (key: string, { cell, value, problem }: Draft) => {
      const label = labelOf(before.elements.get(cell?.table ?? key));
      this.#tell({ kind: "notStored", label, text: String(value), problem });
      forget(key);
    };
    for (const [key, draft] of this.#drafts)
      if (!this.#changes.isWaiting(key) && this.#isOfFileBefore(key)) leave(key, draft);
    // Then what has no place any more, or the text would go to what stands there now.
    for (const [key, draft] of drafts) {
      if (placeNow(key, draft, before, screen).isThere) continue;
      this.#tellLost(key, draft, before);
      forget(key);
    }
    for (const [key, change] of this.#changes.answered(answers)) this.#send(key, change);
    for (const [key, draft] of drafts) {
      if (this.#changes.isWaiting(key)) continue;
      const { isRefused } = placeNow(key, draft, before, screen);
      if (draft.problem === undefined && !isRefused) forget(key);
      else if (this.#isOfFileBefore(key)) leave(key, draft);
      // It stays with the reason, and whoever puts it right sees the drawing that says so.
      else if (draft.problem === undefined) this.#begun.set(key, screen.version);
    }
    if (drafts.size !== this.#drafts.size) this.#drafts = drafts;
  }

  #isOfFileBefore(key: string): boolean {
    const begun = this.#begun.get(key);
    return begun !== undefined && this.#shownFile.isAfter(begun);
  }

  /** What a new session has to put back or to tell, when this one has ended. */
  unstored({ elements, version }: ScreenDescription): readonly Unstored[] {
    return [...this.#drafts].map(([key, draft]) => {
      const id = draft.cell?.table ?? key;
      const element = elements.get(id);
      const mayReturn = !this.#returned.has(key) && !this.#shownFile.isAfter(this.#begun.get(key) ?? version);
      return {
        id,
        type: element?.type ?? "",
        label: labelOf(element),
        draft,
        mayReturn,
        isWaiting: this.#changes.isWaiting(key),
      };
    });
  }

  /** Puts a text of the session before into its field. Answers whether it has a place, or is there already. */
  putBack(screen: ScreenDescription, { id, type, label, draft }: Unstored): boolean {
    const { cell, value } = draft;
    const element = screen.elements.get(id);
    if (element?.type !== type || labelOf(element) !== label) return false;
    if (this.#drafts.has(cell === undefined ? id : cellKey(cell))) return false;
    if (cell !== undefined) {
      if (knownRow(screen, cell.table, cell.row) === undefined) return false;
      this.#returned.add(cellKey(cell));
      this.typeInCell(screen, cell, String(value));
      return true;
    }
    if ("disabled" in element && element.disabled === true) return false;
    if ("value" in element && element.value === value) return true;
    this.#returned.add(id);
    this.typeInField(screen, id, value);
    return true;
  }

  #type(key: string, draft: Draft, now: number): void {
    const seen = this.#begun.get(key) ?? now;
    this.#begun.set(key, seen);
    this.#drafts = new Map(this.#drafts).set(key, draft);
    if (draft.problem === undefined && this.#changes.offer(key, { draft, seen }))
      this.#send(key, { draft, seen });
  }

  #send(
    key: string,
    { draft: { cell, value }, seen }: { readonly draft: Draft; readonly seen: number },
  ): void {
    const n =
      cell === undefined
        ? this.#say({ type: "change", id: key, seen, value })
        : this.#say({
            type: "edit",
            id: cell.table,
            row: cell.row,
            column: cell.column,
            seen,
            value: String(value),
          });
    this.#saidAt = n;
    this.#changes.sent(key, n);
  }

  /** What was typed into something that is gone and the plugin never heard of: it was held back, was no number or too long. */
  #tellLost(key: string, { cell, value, problem }: Draft, before: ScreenDescription): void {
    const id = cell?.table ?? key;
    const isOfRecord = detailsPlaces(before).placeOf.has(id);
    if (!this.#changes.isHeld(key) && (problem === undefined || !isOfRecord)) return;
    const label = labelOf(before.elements.get(id));
    this.#tell({ kind: "notStored", label, text: String(value), problem });
  }
}

const withProblem = (problem: DraftProblem | undefined) => (problem === undefined ? {} : { problem });

/** Whether the field or cell of a draft is still the same one, and whether its last text was refused. */
function placeNow(
  key: string,
  { cell: place }: Draft,
  before: ScreenDescription,
  screen: ScreenDescription,
): { readonly isThere: boolean; readonly isRefused: boolean } {
  if (place === undefined) {
    const field = screen.elements.get(key);
    const isThere = isSameField(field, before.elements.get(key));
    return { isThere, isRefused: field !== undefined && "refused" in field && field.refused === true };
  }
  const { table, row, column } = place;
  const element = elementOf(screen, table, "table");
  const at = element?.columns.findIndex((one) => one.key === column) ?? -1;
  const cell = knownRow(screen, table, row)?.cells[at];
  // A row out of view is not known, which does not mean that it is gone; its draft is settled by the answer.
  return {
    isThere: element !== undefined && at >= 0,
    isRefused: typeof cell === "object" && cell.refused === true,
  };
}
