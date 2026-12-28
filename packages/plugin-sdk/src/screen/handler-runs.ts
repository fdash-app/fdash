import { SCREEN_LIMITS, type ScreenUserMessage } from "@fdash-app/contracts";
import { isHeld, whatOf } from "./element-ages.ts";
import { OvertakenError } from "./overtaken-error.ts";
import type { Handled, PressState } from "./part.ts";

/** Where a handler belongs: a button, a field, or something in a row. What it throws stands there. */
export interface Place {
  readonly id: string;
  readonly row?: string | undefined;
  /** The button of the row, or the column. */
  readonly inRow?: string | undefined;
  /** A button is busy while its handler works. */
  readonly isButton: boolean;
  /** Enter in a field, whose text another handler takes: neither does the work of the other. */
  readonly isEnter?: boolean;
}

interface Run {
  readonly place: Place;
  /** The user has done the same again since then, so only that counts, however it ends. */
  isOutdated?: true;
  /** The file it began for (`#file`). */
  readonly file: number;
  state: PressState;
  /** A second press counts while the first one is at work. */
  mayRepeat?: true;
  /** What identifies the element at the place, as it was drawn first with this state: for another one the state is over. */
  identity?: string;
  /** The version of the update that told its error, once one has. */
  toldIn?: number;
  /** The value beside a refusal, as it was drawn first: with another one the refusal is over. */
  value?: string;
}

/** What the user did was for something that is not there any more, so there is no place to say it at. */
export class ScreenChangedError extends Error {
  /** A text of the user is lost. */
  readonly isLoss: boolean;

  /** `typed`: the text that was not stored, so that the user has it. */
  constructor(typed?: string) {
    super(
      typed === undefined || typed === ""
        ? "The screen changed meanwhile, so this did not count"
        : `The screen changed meanwhile, so this was not stored: ${typed}`,
    );
    this.isLoss = typed !== undefined && typed !== "";
  }
}

/** So many lost texts are told at once; older ones than that nobody puts right any more. */
const MOST_LOST = 10;

const keyOf = (id: string, row = "", inRow = "") => JSON.stringify([id, row, inRow]);

const doneAt = ({ id, row, inRow, isEnter = false }: Place) => `${isEnter} ${keyOf(id, row, inRow)}`;

/** Runs the handlers of the author, and knows which buttons are busy and what failed where. */
export class HandlerRuns {
  readonly #runs = new Map<string, Run>();
  /** What of the user is still being done (`whatOf`), each with the last time it was begun. */
  readonly #working = new Map<string, symbol>();
  /** The newest at each place whose handler has not ended, Enter by itself. */
  readonly #newest = new Map<string, Run>();
  /** Counts the files that a viewer has shown: what was begun for one before has no place in this one. */
  #file = 0;
  /** The newest drawing in which the user has done something. */
  #seen = 0;
  /** The one whose handler is called just now. */
  #now: Run | undefined;
  readonly #onEnd: () => void;
  readonly #onError: (error: unknown) => void;
  #failure: string | undefined;
  /** The version of the update that told it, once one has. */
  #toldIn: number | undefined;
  #lost: readonly string[] = [];

  constructor(onEnd: () => void, onError: (error: unknown) => void) {
    this.#onEnd = onEnd;
    this.#onError = onError;
  }

  /** A button at work is busy whatever it says meanwhile. */
  press(identity: string, id: string, row?: string, action?: string): PressState {
    const run = this.#runs.get(keyOf(id, row, action));
    if (run === undefined || run.state.busy) return run?.state ?? {};
    run.identity ??= identity;
    return run.identity === identity ? run.state : {};
  }

  refusal(identity: string, value: string, id: string, row?: string, column?: string): string | undefined {
    const run = this.#runs.get(keyOf(id, row, column));
    if (run?.state.error === undefined) return undefined;
    run.identity ??= identity;
    run.value ??= value;
    if (run.identity === identity && run.value === value) return run.state.error;
    this.#runs.delete(keyOf(id, row, column));
    return undefined;
  }

  /**
   * Of a handler without a place, or whose place is gone: until the user, who has seen it, does something else or puts it away. That
   * a text was lost stays until it is put away: the next step of the user came perhaps before they could see it.
   */
  get failure(): string | undefined {
    const all = this.#failure === undefined ? this.#lost : [...this.#lost, this.#failure];
    return all.length === 0 ? undefined : all.join("\n");
  }

  /** The user interface has the drawing with this version. */
  told(version: number): void {
    if (this.#failure !== undefined) this.#toldIn ??= version;
    for (const run of this.#runs.values())
      if (run.state.error !== undefined && run.identity !== undefined) run.toldIn ??= version;
  }

  /** The user did something in the drawing with this version. */
  saw(version: number): void {
    this.#seen = Math.max(this.#seen, version);
  }

  /** The user did something in the drawing `seen`: a failure that did not stand there yet has still to be read. */
  #goOn(seen: number): void {
    if (this.#toldIn !== undefined && this.#toldIn <= seen) this.#fail(undefined);
  }

  #fail(reason: string | undefined): void {
    this.#failure = reason;
    this.#toldIn = undefined;
  }

  forgetFailure(): void {
    this.#fail(undefined);
    this.#lost = [];
  }

  /** Forgets what belongs to elements that are gone, or others by now. */
  keepOnly(identityOf: (id: string) => string | undefined): void {
    for (const [key, { place, state, identity }] of this.#runs) {
      const now = identityOf(place.id);
      const isKnown = state.busy ? now?.startsWith("button") : identity === undefined || identity === now;
      const isOther = place.row === undefined && !isKnown;
      if (now === undefined || isOther) this.#runs.delete(key);
    }
  }

  /**
   * A viewer went to another file: what was refused or failed in the one before does not stand in this one. A reason that the
   * user has not seen yet stands above, as does one that comes only now. A button at work stays busy.
   */
  stepped(): void {
    this.#file += 1;
    for (const [key, { place, state, toldIn = Number.POSITIVE_INFINITY }] of this.#runs) {
      if (place.isButton && state.error === undefined) continue;
      if (state.error !== undefined && toldIn > this.#seen) this.#fail(state.error);
      this.#runs.delete(key);
    }
  }

  isBusy({ id, row, inRow }: Place): boolean {
    return this.#runs.get(keyOf(id, row, inRow))?.state.busy === true;
  }

  /** Called within a handler: its button is not busy, as another press takes the place of this one. */
  mayRepeat(): void {
    if (this.#now !== undefined) this.#now.mayRepeat = true;
  }

  /**
   * Says at a place that what the user did there did not count; above everything when there is no such place. `seen`: the drawing in
   * which they did it.
   */
  refuse(place: Place | undefined, seen: number, typed?: string): void {
    this.#goOn(seen);
    const error = new ScreenChangedError(typed);
    if (place === undefined) this.#changed(error);
    else
      this.#runs.set(keyOf(place.id, place.row, place.inRow), {
        place,
        file: this.#file,
        state: { error: reasonOf(error) },
      });
  }

  #changed(error: ScreenChangedError): void {
    const reason = reasonOf(error);
    if (error.isLoss) this.#lost = [...this.#lost, reason].slice(-MOST_LOST);
    else this.#fail(reason);
  }

  /**
   * What the user did. While the handler of a button works a second press of it does nothing, and a key said again because it is held
   * does nothing even where the button takes another press meanwhile.
   */
  run(handler: () => Handled, place?: Place, message?: ScreenUserMessage): void {
    if (place !== undefined && this.isBusy(place)) return;
    const what = message === undefined ? "" : whatOf(message);
    if (message !== undefined && isHeld(message) && this.#working.has(what)) return;
    this.#goOn(message?.seen ?? Number.POSITIVE_INFINITY);
    this.runAside(() => {
      const handled = handler();
      if (!isPromise(handled)) return handled;
      const work = Symbol();
      this.#working.set(what, work);
      const ended = () => {
        if (this.#working.get(what) === work) this.#working.delete(what);
      };
      void Promise.resolve(handled).then(ended, ended);
      return handled;
    }, place);
  }

  /** What nobody did, such as a timer: an older failure still stands. */
  runAside(handler: () => Handled, place?: Place): void {
    const key = place === undefined ? "" : keyOf(place.id, place.row, place.inRow);
    this.#runs.delete(key);
    const file = this.#file;
    const run: Run | undefined = place && { place, file, state: {} };
    let isAtWork = false;
    const isThere = () => run !== undefined && this.#runs.get(key) === run;
    const failed = (error: unknown) => {
      if (error instanceof OvertakenError) {
        ended();
        return;
      }
      this.#onError(error);
      const reason = reasonOf(error);
      if (error instanceof ScreenChangedError) {
        ended();
        this.#changed(error);
      } else if (run?.isOutdated) {
        ended();
      } else if (file !== this.#file) {
        // What the user did there since then was for this file.
        ended();
        this.#fail(reason);
      } else if (run === undefined || !this.#runs.has(key)) this.#fail(reason);
      else if (isThere()) run.state = { error: reason };
      // Else something newer stands there.
    };
    if (run !== undefined) {
      this.#runs.set(key, run);
      this.#begin(run);
    }
    const ended = () => {
      if (isThere()) this.#runs.delete(key);
    };
    try {
      this.#now = run;
      const handled = handler();
      if (!isPromise(handled)) {
        ended();
        return;
      }
      if (run?.place.isButton && run.mayRepeat !== true) run.state = { busy: true };
      const over = () => {
        this.#over(run);
        this.#onEnd();
      };
      void Promise.resolve(handled).then(ended, failed).then(over);
      isAtWork = true;
    } catch (error) {
      failed(error);
    } finally {
      this.#now = undefined;
      if (!isAtWork) this.#over(run);
    }
  }

  /** A run from before a step was for another file, so the same done in this one says nothing of it. */
  #begin(run: Run): void {
    const what = doneAt(run.place);
    const older = this.#newest.get(what);
    if (older?.file === run.file) older.isOutdated = true;
    this.#newest.set(what, run);
  }

  #over(run: Run | undefined): void {
    if (run === undefined) return;
    const what = doneAt(run.place);
    if (this.#newest.get(what) === run) this.#newest.delete(what);
  }
}

export const messageOf = (error: unknown) => (error instanceof Error ? error.message : String(error));

/** Below the message in the log. */
export const stackOf = (error: unknown) =>
  error instanceof Error && error.stack !== undefined ? `\n${error.stack}` : "";

const reasonOf = (error: unknown) => messageOf(error).slice(0, SCREEN_LIMITS.label);

/** Not what a handler returns by the way, such as the `Map` of `(row, typed) => names.set(row, typed)`. */
export const isPromise = (value: unknown): value is PromiseLike<unknown> =>
  typeof value === "object" && value !== null && "then" in value && typeof value.then === "function";
