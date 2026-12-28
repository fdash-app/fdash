import type { ScreenMessage, ScreenOpening, ScreenUserMessage } from "@fdash-app/contracts";
import { AuthorAdvice } from "./author-advice.ts";
import { Closing } from "./closing.ts";
import type { ScreenDefinition } from "./define-screen.ts";
import { Description, type Known, type TopBanner } from "./description.ts";
import { ElementAges, isHeld } from "./element-ages.ts";
import { HandlerRuns, messageOf, stackOf } from "./handler-runs.ts";
import { Keeping } from "./keeping.ts";
import { KeyNames } from "./key-names.ts";
import { Listeners } from "./listeners.ts";
import { IS_INPUT, notDrawn, placeOf, typedIn } from "./message-places.ts";
import { OpenFiles } from "./open-files.ts";
import type { AtCell } from "./part.ts";
import type { View, ViewWithShortcuts } from "./screen.ts";
import { itemOf, type ScreenHost, screenContext } from "./screen-context.ts";
import { ScreenTasks } from "./screen-tasks.ts";
import { TableStates } from "./table-states.ts";
import { Timers } from "./timers.ts";
import { ToldScreen } from "./told-screen.ts";
import { UiCalls } from "./ui-calls.ts";
import { openDefinition, ViewedFile } from "./viewed-file.ts";

const SLOW_VIEW_MS = 100;
/** What a plugin tells by itself (progress) is gathered for so long; an answer to the user never waits. */
const GATHER_MS = 30;
const SAVE_AFTER_MS = 300;

/** One opened screen: runs the author's code, draws its view after everything that happened and tells what changed. */
export class ScreenSession {
  /** Rejects when the screen cannot go on: its `open` or its view threw. */
  readonly failed: Promise<never>;
  readonly #host: ScreenHost;
  readonly #timers: Timers;
  readonly #calls = new UiCalls(() => this.#timers.once("call", 0, () => this.#draw()));
  readonly #tasks = new ScreenTasks(this.#calls);
  readonly #runs: HandlerRuns;
  readonly #keeping: Keeping;
  readonly #files: OpenFiles;
  readonly #viewed: ViewedFile | undefined;
  readonly #tables = new TableStates();
  readonly #listeners = new Listeners();
  readonly #ages = new ElementAges();
  readonly #names = new KeyNames();
  /** Dialogs whose `onClose` is at work. */
  readonly #closing = new Closing();
  readonly #advice = new AuthorAdvice((advice) => this.#host.log.write("warn", advice));
  /** The last view threw, so its state is no good to begin with. */
  #isViewBroken = false;
  #fail: (error: unknown) => void = () => undefined;
  #view: View | undefined;
  #shortcuts: ViewWithShortcuts["shortcuts"] = {};
  /** The newest drawing. */
  #drawn: Description | undefined;
  readonly #told: ToldScreen;
  #isStale = true;
  /** The user interface lost something and wants all of it. */
  #isAsked = false;
  #heard = 0;
  #locale: string;
  #isClosed = false;

  constructor(definition: ScreenDefinition, opening: ScreenOpening, host: ScreenHost) {
    this.#host = host;
    this.#locale = opening.locale;
    this.#timers = new Timers(host.timer);
    this.#keeping = new Keeping(opening, this.#calls, {
      log: (...line) => this.#log(...line),
      onProblem: () => this.redrawSoon(),
    });
    this.#runs = new HandlerRuns(
      () => this.redrawSoon(),
      (error) => this.#log("warn", "A handler of the screen failed", error),
    );
    this.#files = new OpenFiles(
      host.files,
      (listener) => {
        this.#runs.runAside(listener);
        this.redrawSoon();
      },
      (error) => this.#log("error", "The open files are not watched any more", error),
    );
    this.#viewed = ViewedFile.of(opening, {
      files: this.#files,
      saved: this.#keeping.saved,
      calls: this.#calls,
      redraw: () => this.redrawSoon(),
      mayRepeat: () => this.#runs.mayRepeat(),
      log: host.log,
    });
    this.#told = new ToldScreen({
      update: (update) => host.update(update),
      calls: this.#calls,
      ages: this.#ages,
      onTooMuch: (problem) => this.#log("error", "The screen could not be shown", problem),
    });
    this.failed = new Promise((_, reject) => {
      this.#fail = (error) => {
        this.close();
        reject(error);
      };
    });
    this.failed.catch(() => undefined);
    void this.#open(definition, opening);
  }

  async #open(definition: ScreenDefinition, opening: ScreenOpening): Promise<void> {
    const context = screenContext({
      files: opening.files?.map(itemOf),
      host: this.#host,
      saved: this.#keeping.saved,
      remembered: this.#keeping.remembered,
      isOpening: () => this.#view === undefined,
      tasks: this.#tasks,
      calls: this.#calls,
      opened: this.#files,
      locale: () => this.#locale,
      redraw: () => this.redrawSoon(),
      after: (ms, run) =>
        this.#timers.after(ms, () => {
          this.#runs.runAside(run);
          this.#draw();
        }),
      onClose: (listener) => this.#listeners.close.push(listener),
      onFilesDropped: (listener) => this.#listeners.dropped.push(listener),
      onPlan: (listener) => this.#listeners.plan.push(listener),
      onSettingsChanged: (listener) => this.#listeners.settings.push(listener),
    });
    try {
      const { view, shortcuts } = await openDefinition(definition, context, this.#viewed);
      this.#view = view;
      this.#shortcuts = shortcuts;
      this.#draw();
    } catch (error) {
      this.#log("error", "The screen could not be opened", error);
      this.#fail(error);
    }
  }

  receive(messages: readonly ScreenMessage[]): void {
    if (this.#isClosed) return;
    for (const message of messages) {
      this.#heard = message.n;
      this.#handle(message);
      this.#isStale = true;
    }
    const before = this.#told.drawing;
    this.#draw();
    this.#advice.typed(messages, before, this.#told.drawing);
  }

  redrawSoon(): void {
    this.#isStale = true;
    this.#timers.once("draw", GATHER_MS, () => this.#draw());
  }

  close(): void {
    if (this.#isClosed) return;
    this.#isClosed = true;
    this.#timers.close();
    this.#files.close();
    for (const closer of this.#listeners.close) closer();
  }

  #handle(message: ScreenMessage): void {
    if ("seen" in message) {
      this.#byUser(message);
      return;
    }
    switch (message.type) {
      case "repeat":
        this.#isAsked = true;
        this.#viewed?.askAgain();
        return;
      case "answer":
        this.#calls.answered(message);
        // Whoever waits for it goes on in a moment, and may change something.
        this.redrawSoon();
        // Such as the number of a task: were it lost, the task would be started again.
        this.#timers.once("answer", 0, () => this.#save());
        return;
      case "job":
        this.#runs.runAside(() => this.#tasks.heard(message.job));
        return;
      case "files":
      case "plan":
      case "settings":
        this.#listeners.heard(message, this.#runs);
        return;
      case "locale":
        this.#locale = message.locale;
        return;
      case "rows":
        this.#tables.shown(message);
        return;
      case "around":
        this.#viewed?.heard(message);
    }
  }

  /**
   * Looks at a drawing made after the message before: that one may have enabled the button pressed now, or put another
   * element at its place.
   */
  #byUser(message: ScreenUserMessage): void {
    this.#advice.done(message);
    const drawing = this.#newest();
    if (drawing === undefined) return;
    const told = this.#told.drawing;
    if (this.#ages.isAnother(message, told, drawing)) {
      if (isHeld(message) || !IS_INPUT.has(message.type) || this.#ages.isRepeated(message)) return;
      const place = placeOf(message, drawing);
      if (place !== undefined && this.#runs.isBusy(place)) return;
      // What was typed for another field must not stand in this one.
      const isSame = message.type !== "change" && drawing.isRelabelled(message.id, told);
      this.#runs.refuse(isSame ? place : undefined, typedIn(message));
      this.#advice.relabelled(message.id, told, drawing);
      return;
    }
    if (message.type === "sort") {
      this.#tables.sorted(message);
      return;
    }
    const listener = drawing.listenerOf(message);
    if (listener === undefined) {
      // The user interface sends nothing for what it shows as disabled, so the user saw it otherwise.
      const wasThere = !isHeld(message) && told?.listenerOf(message) !== undefined;
      if (IS_INPUT.has(message.type) && wasThere && !this.#ages.isRepeated(message))
        this.#runs.refuse(placeOf(message, drawing), typedIn(message));
      return;
    }
    if (this.#ages.isRepeated(message) && message.type !== "press") return;
    const atCell: AtCell = (row, column, handler) =>
      this.#runs.runAside(handler, { id: message.id, row, inRow: column, isButton: false });
    const handler = () => this.#advice.watched(message.type, listener(atCell), this.#look);
    const run = message.type === "dismiss" ? () => this.#closing.until(message.id, handler()) : handler;
    this.#runs.run(run, placeOf(message, drawing), message);
    if (message.type === "press" || message.type === "open") this.#ages.pressed(message, this.#told.version);
  }

  /** What the user was told last, and how everything is now. */
  readonly #look = () => ({
    told: this.#told.drawing,
    now: () => {
      this.#isStale = true;
      return this.#newest();
    },
  });

  /** The drawing of how everything is now; `undefined` while the screen opens or when it failed. */
  #newest(): Description | undefined {
    if (this.#view === undefined || this.#isClosed) return undefined;
    if (!this.#isStale) return this.#drawn;
    try {
      const began = this.#host.now();
      this.#drawn = new Description(this.#parts(this.#view), this.#known(), this.#shortcuts);
      this.#isStale = false;
      this.#isViewBroken = false;
      const ms = Math.round(this.#host.now() - began);
      if (ms > SLOW_VIEW_MS) this.#host.log.write("warn", `The view of the screen took ${ms} ms`);
      return this.#drawn;
    } catch (error) {
      this.#isViewBroken = true;
      this.#log("error", "The view of the screen failed", error);
      if (this.#drawn === undefined) {
        this.#fail(error);
        return undefined;
      }
      // The screen before stays, with its variables: what the user does next may put it right.
      this.#drawn = Description.below(notDrawn(error), this.#drawn);
      this.#isStale = false;
      return this.#drawn;
    }
  }

  #parts(view: View): ReturnType<View> {
    const parts = view();
    // What stands before an element that cannot show a kept value, or can again, has used the other one.
    return this.#keeping.haveMoved() ? view() : parts;
  }

  #draw(): void {
    this.#isStale = true;
    const next = this.#newest();
    if (this.#isClosed) return;
    if (next === undefined) {
      this.#told.tell(this.#heard);
      return;
    }
    // Before what is told: whoever closes the tab waits for the answer to what they did, not for more.
    this.#isStale = !this.#isViewBroken && this.#keeping.remember();
    const newest = this.#newest() ?? next;
    const drawing = this.#told.draw(newest, this.#heard, this.#isAsked);
    if (drawing instanceof Error) {
      this.#fail(drawing);
      return;
    }
    if (drawing !== newest) this.#drawn = drawing;
    this.#isAsked = false;
    this.#forgetGone(drawing);
    this.#timers.once("save", SAVE_AFTER_MS, () => this.#save());
  }

  /** What comes back after it was gone is a new one. */
  #forgetGone(drawing: Description): void {
    this.#tables.keepOnly(drawing.elements);
    this.#runs.keepOnly((id) => drawing.identityOf(id));
  }

  /** A moment after the last change. The states that broke the view are no good to begin with. */
  #save(): void {
    if (!this.#isViewBroken && this.#keeping.save()) this.#draw();
  }

  #known(): Known {
    const banners: TopBanner[] = [];
    const { failure } = this.#runs;
    const { problem } = this.#keeping;
    if (problem !== undefined) banners.push({ id: "problem", text: problem });
    if (failure !== undefined)
      banners.push({ id: "failure", text: failure, onClose: () => this.#runs.forgetFailure() });
    return {
      banners,
      pressState: (...place) => this.#runs.press(...place),
      refusal: (...place) => this.#runs.refusal(...place),
      window: this.#tables.window,
      sort: this.#tables.sort,
      sorter: this.#tables.sorter,
      isClosing: (id) => this.#closing.has(id),
      nameOf: (keys) => this.#names.nameOf(keys),
    };
  }

  #log(level: "warn" | "error", what: string, error: unknown): void {
    this.#host.log.write(level, `${what}: ${messageOf(error)}${stackOf(error)}`);
  }
}
