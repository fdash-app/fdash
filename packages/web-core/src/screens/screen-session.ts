import type { CarriedScreen, ScreenMessage, ScreenUpdate } from "@fdash-app/contracts";
import { CameAlong } from "./came-along.ts";
import { carriedView, type Left } from "./carried.ts";
import { type ClosedPart, ClosedParts, closedBy } from "./closed-parts.ts";
import { follows, kept, NOTHING_DESCRIBED, type ScreenDescription, withUpdate } from "./description.ts";
import { unaskedDialogs } from "./dialogs.ts";
import type { DraftValue, ScreenCellPlace } from "./drafts.ts";
import { EnteredField } from "./entered-field.ts";
import { detailsPlaces } from "./field-places.ts";
import { AskedFocus } from "./focus.ts";
import { lostWith, Notices, notStored, type ScreenNews } from "./notices.ts";
import type { Unnumbered } from "./outbox.ts";
import { ScreenTexts } from "./screen-texts.ts";
import { NOTHING_SHOWN, type ScreenView } from "./screen-view.ts";
import { SessionBefore } from "./session-before.ts";
import { ShownFile } from "./shown-file.ts";
import { type Ahead, isThereStill, StepsAhead, shownIn, type TypedElsewhere, textOf } from "./steps-ahead.ts";
import { structureProblem } from "./structure.ts";
import { TablesTold } from "./tables-told.ts";
import type { TypedAt } from "./typed-ahead.ts";
import { TypedTexts } from "./typed-texts.ts";
import { type GoneTo, isRowGoneTo, type Unstored } from "./unstored.ts";
import { UntilAnswered } from "./until-answered.ts";
import type { UpdateResult } from "./update-result.ts";
import { rowActedOn, type UserAction } from "./user-action.ts";

/**
 * The state of one opened screen on the side of the user interface, without any drawing (ADR-0050): takes the updates
 * of the plugin and what the user does, and says what to draw and what to tell the plugin.
 *
 * Who owns a typed text at which moment stands in docs/architecture/described-screens-notation.md. In short: no letter is
 * refused; `TypedTexts` keeps it until the plugin has answered it, `StepsAhead` while its record is not here yet.
 */
export class ScreenSession {
  readonly #say: (message: Unnumbered) => number;
  readonly #onChange: () => void;
  #view: ScreenView;
  /** As the plugin described it, with what the user closed. */
  #described: ScreenDescription = NOTHING_DESCRIBED;
  readonly #closed: ClosedParts;
  /** The last message, the last one the plugin has answered, the last press, and the last step that may lead to another record. */
  #said: number;
  #answers = 0;
  #pressed: number;
  #steppedAt = 0;
  readonly #notices = new Notices();
  readonly #texts: TypedTexts;
  readonly shownFile = new ShownFile();
  readonly #ahead = new StepsAhead(this.shownFile);
  readonly #cameAlong = new CameAlong();
  #goneTo: GoneTo;
  readonly #before: SessionBefore;
  readonly #tables: TablesTold;
  readonly #waiting = new UntilAnswered(this.shownFile);
  /** Where a drawing asks whether a field gets the focus. */
  readonly askedFocus = new AskedFocus();
  /** Where a drawing of a text says how it is, and hears what to do. */
  readonly texts = new ScreenTexts((message) => this.#say(message));
  #isRepeating = false;

  /** `say` sends a message and answers its number. `carried`: the session as the window left it that had it before. */
  constructor(say: (message: Unnumbered) => number, onChange: () => void, carried?: CarriedScreen) {
    const { said = 0, pressed = 0, closed, folded = [], tables } = carried ?? {};
    [this.#said, this.#pressed] = [said, pressed];
    this.#closed = new ClosedParts(closed);
    this.#view = { ...NOTHING_SHOWN, folded: new Map(folded.map(({ id, isFolded }) => [id, isFolded])) };
    const sayAlone = (message: Unnumbered) => {
      this.#said = say(message);
      return this.#said;
    };
    this.#say = (message) => {
      // What the plugin does next may take the border away, or build on its place.
      this.#waiting.sayHeld(this.#say);
      return sayAlone(message);
    };
    this.#onChange = onChange;
    this.#texts = new TypedTexts(this.#say, this.shownFile, (news) => this.#notices.note(news));
    this.#tables = new TablesTold({ step: (message) => this.#sayStep(message), rows: sayAlone }, tables);
    this.#before = new SessionBefore(this.#texts, this.#waiting, this.#notices, (one) => this.#sayStep(one));
  }

  get view(): ScreenView {
    return this.#view;
  }

  /** The plugin has answered everything, and nothing waits to be said. */
  get isSettled(): boolean {
    const isKept = this.isAhead || this.#texts.isBusy || this.#waiting.isHolding;
    return !isKept && this.#answers >= this.#said;
  }

  /** Something the user typed waits for its record, so it cannot be sent yet. */
  get isAhead(): boolean {
    return !this.#ahead.isEmpty;
  }

  /** Takes an update of the plugin. */
  update(update: ScreenUpdate): UpdateResult {
    const { answers, calls = [] } = update;
    const before = this.#described;
    // Also of one that cannot be drawn, as an update before it is lost: the plugin shows another file.
    this.shownFile.updated(update);
    if (!follows(before, update)) {
      if (update.version > before.version && !this.#isRepeating) this.repeat();
      return { ok: true, calls };
    }
    if (update.whole === true) this.#isRepeating = false;
    const screen = withUpdate(before, update, this.#tables.asked);
    const problem = screen.elements === before.elements ? undefined : structureProblem(screen);
    if (problem !== undefined) return { ok: false, problem };
    const isAnswer = this.#pressed > this.#answers && this.#pressed <= answers;
    const pushed = this.#tables.updated(before, screen, answers, this.isAhead);
    if (pushed !== "same") {
      this.#goneTo = pushed;
      if (pushed !== undefined && this.isAhead) this.#moved(pushed.table, pushed.row);
    }
    if (isRowGoneTo(this.#goneTo)) this.#goneTo = this.#tables.withCursorNow(this.#goneTo);
    this.#described = screen;
    this.askedFocus.answered(this.#answers, answers);
    this.#answers = answers;
    this.#waiting.answered(answers, screen);
    this.#closed.answered(screen, this.#pressed, answers);
    this.#view = {
      ...this.#view,
      screen: this.#closed.hiddenIn(screen),
      tables: this.#tables.views,
      folded: before.version === 0 ? this.#view.folded : kept(this.#view.folded, screen, before),
      unasked: unaskedDialogs(this.#view.unasked, before, screen, isAnswer),
    };
    this.#texts.answered(answers, before, this.#view.screen);
    this.texts.answered(answers, screen);
    this.#cameAlong.keepOnly(screen.elements);
    // The cursors come after what was typed before them.
    this.#tables.answered(this.#view.screen, answers);
    this.#before.putBack(this.#view.screen);
    this.#goOn();
    this.#changed();
    return { ok: true, calls };
  }

  /** Something was lost, perhaps also what was asked for before: asks for the whole screen. */
  repeat(): void {
    this.#isRepeating = true;
    this.#say({ type: "repeat" });
  }

  /** Takes over what was typed in the session before this one, whose plugin did not answer it. Comes before the first update. */
  goOnFrom(before: Left): void {
    this.#notices.goOnFrom(before.view.notices);
    this.#before.take(before);
  }

  readonly borders = () => this.#waiting.ownPlaces;

  /** What was typed or pasted and has no answer. */
  unstored(): readonly Unstored[] {
    const { screen } = this.#view;
    return [...this.#texts.unstored(screen), ...this.#ahead.unstored(), ...this.#waiting.unstored(screen)];
  }

  /** For the window that goes on with this session, which is settled. `said`: the number of the last message. */
  carried(session: string, said: number): CarriedScreen {
    const [closed, tables] = [this.#closed.carried(), this.#tables.carried()];
    return { session, said, pressed: this.#pressed, closed, tables, ...carriedView(this) };
  }

  /** A key moved a border whose place the plugin keeps. It hears of it with whatever is said next, or with `bordersStand`. */
  moveBorder(id: string, place: number): void {
    this.#before.isOver();
    this.askedFocus.acted();
    this.#waiting.hold(id, place, this.#view.screen.version);
    this.#changed();
  }

  /** The user moves no border any more. */
  bordersStand(): void {
    this.#waiting.sayHeld(this.#say);
  }

  /** Says what is kept back, as no answer can be waited for any more. */
  flush(): void {
    this.bordersStand();
    this.#texts.sendHeld();
  }

  /** Tells the user something above the screen. */
  tell(news: ScreenNews): void {
    this.#notices.note(news);
    this.#changed();
  }

  /** fdash did not take a message to the plugin: what was typed or pasted with it is told as lost. */
  refused(message: ScreenMessage): void {
    this.#waiting.refused(message);
    this.#changed();
    const lost = lostWith(message, this.#described);
    if (lost !== undefined) this.tell(lost);
  }

  /** The user has read a notice. */
  forget(n: number): void {
    this.#notices.drop(n);
    this.#changed();
  }

  /** The user changed a field. `at`: where in its text, as far as the user interface knows it. */
  change(id: string, typed: DraftValue, typedAt?: TypedAt): void {
    const { screen, drafts } = this.#view;
    const element = screen.elements.get(id);
    if (element === undefined) return;
    this.#before.isOver();
    this.askedFocus.changed(element, this.#said);
    const isEarly = detailsPlaces(screen).placeOf.has(id) && (this.isAhead || this.#isUnderWay);
    // On the way to another record nothing of this one is undone any more.
    const isStaying = !isEarly || this.#goneTo === "anywhere";
    const [value, at] = isStaying ? this.#cameAlong.meant(id, typed, typedAt) : [typed, typedAt];
    if (isEarly) {
      this.#ahead.type(screen, drafts, { element, value, at, goneTo: this.#goneTo });
      this.#goOn();
    } else this.#type(id, value);
    this.#changed();
  }

  /** The user edited a cell. */
  edit(cell: ScreenCellPlace, value: string): void {
    this.#before.isOver();
    this.askedFocus.changed("cell", this.#said);
    this.#type(cell, value);
    this.#changed();
  }

  /** Everything else the user does. What was typed before goes first, as the plugin may build on it. `seen`: the drawing they did it in. */
  act(action: UserAction, seen = this.#view.screen.version): void {
    const [{ screen }, { type, id }, began] = [this.#view, action, this.#texts.seenFor(action.id, seen)];
    this.#before.isOver();
    this.askedFocus.acted();
    const row = rowActedOn(action, screen);
    const place = type === "submit" ? detailsPlaces(screen).placeOf.get(id) : undefined;
    const entered =
      place !== undefined && this.#isUnderWay ? new EnteredField(screen, place, this.#goneTo) : undefined;
    const isOnTheWay = (this.isAhead || this.#isUnderWay) && this.#goneTo !== "anywhere";
    const elsewhere = entered?.next ?? (isOnTheWay ? "unclear" : "anywhere");
    this.#goneTo =
      row === undefined ? elsewhere : { table: id, row, cursor: this.#tables.views.get(id)?.cursor.row };
    const closes = type === "dismiss" ? closedBy(screen, id) : undefined;
    if (closes !== undefined) this.#close(closes, Number.POSITIVE_INFINITY);
    const waiting = this.#waiting.add(action, began);
    this.#step(entered !== undefined, () => {
      const field = entered?.arrived(this.#view.screen);
      const said = field === undefined ? action : ({ type: "submit", id: field } as const);
      const isAsMeant = field === undefined || this.shownFile.isAfter(began);
      const version = isAsMeant ? began : this.#view.screen.version;
      const n = this.#sayStep({ ...said, seen: this.#texts.seenFor(said.id, version) });
      if (type === "press" || type === "open" || type === "submit") this.#pressed = n;
      waiting?.(n);
      if (closes !== undefined && this.#closed.has(closes)) this.#close(closes, n);
    });
    this.#changed();
  }

  /** The user moved the cursor of a table to a place. `isHeard`: the plugin follows; else what stands beside the table stays of the row before. */
  cursorTo(table: string, at: number, isHeard = true): void {
    const moved = this.#tables.moveTo(this.#view.screen, table, at, isHeard);
    if (moved === undefined) return;
    this.#view = { ...this.#view, tables: this.#tables.views };
    if (isHeard) {
      this.#before.isOver();
      this.#goneTo = moved.row === undefined ? undefined : { table, row: moved.row, cursor: moved.row };
      this.#moved(table, moved.row);
    }
    this.#changed();
  }

  /** The rows of a table that are in view now, from `first` up to `end`. */
  showRows(table: string, first: number, end: number): void {
    this.#tables.show(this.#view.screen, table, first, end);
  }

  /** The plugin wants the focus in a field with this label. `false`: there is none that can be used. */
  focus(label: string): boolean {
    const folded = this.askedFocus.ask(this.#view, label);
    if (folded === undefined) return false;
    this.#view = { ...this.#view, folded };
    this.#onChange();
    return true;
  }

  /** The user goes into a text field by its shortcut. The plugin hears nothing of it. */
  goTo(field: string): void {
    this.#view = { ...this.#view, folded: this.askedFocus.goTo(this.#view, field) };
    this.#onChange();
  }

  /** The user closed a dialog, a panel or details while the plugin hears nothing. Another session shows them again if they are still open there. */
  hide(id: string): void {
    const closes = closedBy(this.#view.screen, id);
    if (closes !== undefined) this.#close(closes, Number.POSITIVE_INFINITY);
    this.#onChange();
  }

  fold(section: string, isFolded: boolean): void {
    this.#view = { ...this.#view, folded: new Map(this.#view.folded).set(section, isFolded) };
    this.#onChange();
  }

  /** Draws the texts, the borders and the notices as they are now. */
  #changed(): void {
    const [before, { places }, { all: notices }] = [this.#view, this.#waiting, this.#notices];
    const drafts = this.#ahead.over(this.#texts.drafts, before.screen);
    if (drafts !== before.drafts || places !== before.places || notices !== before.notices)
      this.#view = { ...before, drafts, places, notices };
    this.#onChange();
  }

  #type(at: string | ScreenCellPlace, value: DraftValue): void {
    const { screen } = this.#view;
    const element = screen.elements.get(typeof at === "string" ? at : at.table);
    if (element === undefined) return;
    const typed: TypedElsewhere = { at, value, element, seen: screen.version };
    if (this.isAhead) this.#ahead.add({ kind: "text", ...typed });
    else this.#typeNow(typed);
  }

  #typeNow({ at, value, seen }: TypedElsewhere): void {
    const { screen } = this.#view;
    if (typeof at === "string") this.#texts.typeInField(screen, at, value, { seen });
    else this.#texts.typeInCell(screen, at, String(value), seen);
  }

  /** The cursor of a table went to a row: the plugin hears of it. */
  #moved(table: string, row: string | undefined): void {
    this.#step(false, () => this.#tables.tellMove(this.#view.screen, table, row));
  }

  /** Does it now, or once its turn has come. */
  #step(waits: boolean, run: () => void): void {
    if (waits || this.isAhead) this.#ahead.add({ kind: "step", waits, run });
    else run();
  }

  #sayStep(message: Unnumbered): number {
    this.#texts.sendHeld();
    this.#steppedAt = this.#say(message);
    return this.#steppedAt;
  }

  /** Whether the plugin still has to answer a step of the user, so the details may be of another record soon. */
  get #isUnderWay(): boolean {
    return this.#steppedAt > this.#answers || this.#tables.isMoving(this.#answers);
  }

  /** Does what waited, as far as its turn has come. */
  #goOn(): void {
    for (;;) {
      const next = this.#ahead.next(!this.#isUnderWay);
      if (next === undefined) return;
      this.#doNow(next);
    }
  }

  #doNow(next: Ahead): void {
    if (next.kind === "step") next.run();
    else if (next.kind === "text") {
      if (isThereStill(next, this.#view.screen)) this.#typeNow(next);
      else this.#notices.note(notStored(next.element, String(next.value)));
    } else {
      const { screen } = this.#view;
      const found = this.#ahead.placeOf(next, screen, this.#texts.drafts);
      if (found !== undefined) {
        this.#cameAlong.add(found.id, next, shownIn(screen, this.#texts.drafts, found.id));
        this.#texts.typeInField(screen, found.id, found.draft.value, found.draft);
      } else if (textOf(next) !== "")
        this.#notices.note({ kind: "notStored", label: next.label, text: textOf(next) });
    }
  }

  #close(what: ClosedPart, n: number): void {
    this.#closed.close(what, n);
    this.#view = { ...this.#view, screen: this.#closed.hiddenIn(this.#described) };
  }
}
