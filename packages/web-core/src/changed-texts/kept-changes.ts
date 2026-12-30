/**
 * Brings what was typed to the core and the core's news to the text (ADR-0061). Everything that asks the core is a step of one loop, so
 * no two requests of a text overlap, and an event that comes before the answer to a request waits until that is understood. So only the
 * user can do something between two answers: type, press a button, leave. Three rules make that safe, each in one place:
 * - a text that can be typed in is replaced only by `TextTasks`' `#replace`, which asks at that moment whether something is unsaved;
 * - what the user gives up cannot be typed in from the press of the button on (`WantedTasks`);
 * - what has not reached the core is at risk while anything but the sending of steps is under way (`Leaving`).
 */
import type { ChangedFileEventDto } from "@fdash-app/contracts";
import { type Asked, CoreNews, type Task } from "./core-news.ts";
import { Leaving } from "./leaving.ts";
import type { ChangedTextDeps, RescuedText } from "./ports.ts";
import { SaveWanted } from "./save-wanted.ts";
import type { TextInHand } from "./text-in-hand.ts";
import type { NoticeAct, TextNotice } from "./text-notice.ts";
import { TextSender } from "./text-sender.ts";
import { TextStanding } from "./text-standing.ts";
import { type Outcome, type TaskHooks, TextTasks } from "./text-tasks.ts";
import { Tries } from "./tries.ts";
import { Waiting } from "./waiting.ts";
import { isWish, taskOf, WantedTasks } from "./wanted-tasks.ts";

/** What was typed goes to the core after so long; the first of it at once, so that there is something kept, and as well when it is much. */
const SEND_MS = 1_000;
const SEND_AT_ONCE_BYTES = 16 * 1024;
export class KeptChanges {
  readonly #deps: ChangedTextDeps;
  readonly #hand: TextInHand;
  readonly #changed: () => void;
  readonly #standing: TextStanding;
  readonly #news: CoreNews;
  readonly #tasks: TextTasks;
  readonly #sender: TextSender;
  readonly #leaving: Leaving;
  readonly #tries: Tries;
  readonly #save = new SaveWanted();
  readonly #wanted: WantedTasks;
  readonly #events: ChangedFileEventDto[] = [];
  /** What is under way. */
  #asking: Asked | undefined;
  #wasTooLong = false;
  #isDue = false;
  #timer: (() => void) | undefined;
  #isRunning = false;
  #isOver = false;
  readonly #kept = new Waiting();

  constructor(
    deps: ChangedTextDeps,
    hand: TextInHand,
    hooks: Omit<TaskHooks, "ask"> & { readonly changed: () => void },
  ) {
    [this.#deps, this.#hand, this.#changed] = [deps, hand, hooks.changed];
    this.#standing = new TextStanding(hand);
    this.#standing.rescued = deps.rescued;
    const text = { hand, standing: this.#standing, save: this.#save };
    this.#wanted = new WantedTasks(this.#standing);
    const ask = (task: Task) => this.#wanted.add(task);
    this.#news = new CoreNews(text, deps, ask);
    this.#sender = new TextSender(deps, text, this.#news);
    this.#leaving = new Leaving(deps, text, this.#sender);
    this.#tasks = new TextTasks(deps, text, this.#news, { ...hooks, ask });
    this.#tries = new Tries(deps.schedule, () => this.#sendNow());
  }

  get state() {
    return this.#standing.state;
  }

  get id(): string | undefined {
    return this.#standing.kept?.id;
  }

  get isSaving(): boolean {
    return this.#save.isBusy;
  }

  get isUnsaved(): boolean {
    return this.#standing.isUnsaved;
  }

  /** The core has all that is unsaved. */
  get isKept(): boolean {
    return this.#standing.isKept;
  }

  /** The letters of what `leave` would send. */
  get leaveLetters(): number {
    return this.#leaving.letters;
  }

  /** What was typed, for the view that is opened in the place of this one after its logic broke. */
  get rescued(): RescuedText | undefined {
    return this.#standing.toRescue;
  }

  /** Whether the page would take something with it that `leave` cannot send any more. */
  get isAtRisk(): boolean {
    const isAsking = this.#asking !== undefined && this.#asking !== "send";
    const isHeard = this.#events.length === 0 && this.#wanted.isEmpty;
    return this.#leaving.isAtRisk(isHeard && !isAsking && !this.#tries.isAway);
  }

  get notice(): TextNotice | undefined {
    return this.#standing.notice(this.#tries.isAwayForLong);
  }

  open(): void {
    this.#ask("open");
  }

  typed(): void {
    this.#changed();
    if (this.#standing.isTooLong) this.#wasTooLong = true;
    if (this.#hand.unsentBytes >= SEND_AT_ONCE_BYTES) this.#sendNow();
    else this.#go();
  }

  save(directly: boolean): Promise<boolean> {
    const now = this.#standing;
    if (now.state !== "editing") return Promise.resolve(false);
    if (!now.isUnsaved && !this.#save.isBusy) return Promise.resolve(true);
    if (!now.canSave) return Promise.resolve(false);
    [now.notSaved, now.trouble] = [undefined, undefined];
    this.#tries.forgive("save");
    const isSaved = this.#save.want(directly, this.#hand.last);
    if (this.#tries.isWaiting) this.#save.delayed();
    this.#sendNow();
    return isSaved;
  }

  flush(): Promise<boolean> {
    const isKept = this.#kept.wait();
    this.#sendNow();
    this.#rest();
    return isKept;
  }

  /** The user gives up what this view has unsaved, and nothing that another one has. */
  discard(): Promise<boolean> {
    const { state, isDropping } = this.#standing;
    if (state !== "editing" && state !== "failed" && !isDropping) return Promise.resolve(false);
    const isDiscarded = this.#wanted.whenDiscarded();
    if (state === "failed") {
      // What is under way may still bring something to the core.
      this.#wanted.isLettingGo = true;
      this.#go();
    } else if (!isDropping) this.#choose("discard");
    return isDiscarded;
  }

  answer(act: NoticeAct): void {
    const now = this.#standing;
    const task = taskOf(act);
    if (task !== undefined) this.#choose(task);
    if (act === "save") void this.save(true);
    if (act === "retry") {
      now.trouble = undefined;
      if (now.state === "failed") this.#openAgain();
      this.connected();
    }
  }

  look(): void {
    const { state } = this.#standing;
    if (state === "opening") return;
    if (state === "failed" || state === "tooLarge") this.#openAgain();
    else this.#ask(state === "editing" ? "look" : "sync");
  }

  connected(): void {
    this.#tries.forgive("send");
    this.#tries.forgive("task");
    this.#wanted.add("sync");
    this.#tries.now();
    this.#sendNow();
  }

  heard(event: ChangedFileEventDto): void {
    this.#events.push(event);
    this.#go();
  }

  /** Sends what is not kept if it has at most so many letters, and answers how many it had. */
  leave(room: number): number {
    if (this.state !== "editing") return 0;
    for (const event of this.#events.splice(0)) this.#news.heard(event);
    this.#leaving.dropUnchanged();
    this.#makeWhole();
    return this.#leaving.send(room);
  }

  end(): void {
    if (this.#isOver) return;
    this.#leaving.dropUnchanged();
    this.#isOver = true;
    this.#tries.stop();
    this.#timer?.();
    this.#save.failed();
    this.#kept.answer(false);
    this.#wanted.isOver(false);
  }

  #choose(task: Task): void {
    this.#wanted.choose(task);
    this.#changed();
    if (isWish(task)) this.#tries.now();
    this.#go();
  }

  /** The user gives up a text that is not shown. */
  async #letGo(): Promise<void> {
    this.#wanted.isLettingGo = false;
    const outcome = await this.#tasks.letGo();
    this.#wanted.isOver(outcome === undefined);
  }

  #openAgain(): void {
    // Only a new one can go on with what was typed.
    if (this.isBroken) return;
    this.#standing.state = "opening";
    this.#standing.trouble = undefined;
    this.#ask("open");
  }

  /** The core has nothing of the text any more, or not all: what it gets has to follow the save. */
  #makeWhole(): void {
    if (this.#standing.kept === undefined && this.isUnsaved && !this.#hand.isWhole) this.#news.oneStep();
  }

  #ask(task: Task): void {
    this.#wanted.add(task);
    this.#go();
  }

  #sendNow(): void {
    this.#isDue = true;
    this.#go();
  }

  #sendSoon(): void {
    this.#timer ??= this.#deps.schedule(SEND_MS, () => {
      this.#timer = undefined;
      this.#sendNow();
    });
  }

  #go(): void {
    if (!this.#isRunning && !this.#isOver) void this.#run();
  }

  async #run(): Promise<void> {
    this.#isRunning = true;
    try {
      for (let next = this.#next(); next !== undefined; next = this.#next()) {
        await next();
        if (this.#isOver) return;
        this.#changed();
      }
    } catch (error) {
      this.#fail(error);
    } finally {
      this.#isRunning = false;
    }
    this.#rest();
    this.#changed();
    if (this.#wanted.isLettingGo) this.#go();
  }

  /** The logic is of no use any more. What the core has is there when the file is opened again. */
  broke(error: unknown): void {
    this.#fail(error);
    this.#rest();
    this.#changed();
  }

  get isBroken(): boolean {
    return this.#standing.isBroken;
  }

  #fail(error: unknown): void {
    const now = this.#standing;
    [now.state, now.isBroken, now.isDropping] = ["failed", true, false];
    now.trouble = { why: String(error) };
    this.#save.failed();
    this.#wanted.failed();
  }

  /** Nothing goes on: what is not kept by now waits for something. */
  #rest(): void {
    if (!this.#isRunning) this.#kept.answer(this.#standing.isKept);
  }

  #next(): (() => Promise<void>) | undefined {
    if (this.#isOver) return undefined;
    if (this.state === "failed") return this.#wanted.isLettingGo ? () => this.#letGo() : undefined;
    const event = this.#events.shift();
    if (event !== undefined) return async () => this.#news.heard(event);
    if (this.#tries.isWaiting) return undefined;
    const task = this.#wanted.next;
    if (task !== undefined) return () => this.#do(task);
    return this.#standing.canSend ? this.#nextOfText() : undefined;
  }

  #nextOfText(): (() => Promise<void>) | undefined {
    const [hand, now, save] = [this.#hand, this.#standing, this.#save.next];
    if (this.#wasTooLong) {
      this.#wasTooLong = false;
      this.#news.sendAgain();
    }
    if (save !== undefined && now.kept !== undefined && hand.sent >= save.upTo)
      // What another program wrote of the text comes first: the core begins from the file as it is.
      return () =>
        this.#await("save", () => this.#sender.startSave({ ...save, upTo: now.unnoted ?? save.upTo }));
    if (now.kept === undefined) {
      if (!now.isUnsaved) {
        // There is nothing to save, and nothing to keep.
        this.#save.saved(hand.last);
        return now.replaces === undefined ? undefined : () => this.#do("clear");
      }
      this.#makeWhole();
    }
    if (!hand.hasUnsent) {
      this.#isDue = false;
      return undefined;
    }
    if (!this.#isDue && save === undefined && now.kept !== undefined) {
      this.#sendSoon();
      return undefined;
    }
    return () => {
      this.#isDue = false;
      return this.#await("send", () => this.#sender.send());
    };
  }

  /** Every request goes through here. */
  async #await(asked: Asked, act: () => Promise<Outcome>): Promise<void> {
    this.#asking = asked;
    const outcome = await act().finally(() => {
      this.#asking = undefined;
    });
    this.#came(outcome, asked);
  }

  async #do(task: Task): Promise<void> {
    if (!this.#wanted.begin(task)) return;
    await this.#await("task", async () => {
      const outcome = await this.#tasks.do(task);
      const isLater = outcome?.is === "later" || outcome?.is === "saving";
      if (isLater || (outcome?.is === "away" && !isWish(task))) this.#wanted.add(task);
      else if (isWish(task)) this.#wanted.isOver(outcome === undefined);
      return outcome;
    });
  }

  /** What comes of a request that was `outcome`. */
  #came(outcome: Outcome, asked: Asked): void {
    const came = this.#tries.came(outcome, asked);
    if (came.is === "refused") this.#news.refused(came.refusal, asked, came.isHopeless);
    if (came.is !== "away") return;
    this.#save.delayed();
    this.#wanted.failed();
    this.#kept.answer(false);
  }
}
