import type { CarriedScreen, ErrorBody, FrameJob, WsServerMessage } from "@fdash-app/contracts";
import type { CoreSignal } from "../ports/core-client.ts";
import { Attempts } from "./attempts.ts";
import { type Ended, isTypedAhead, type Left, leftOf } from "./carried.ts";
import { errorBody, LastWords, typedOf } from "./last-words.ts";
import { type Cut, type HandedOver, type HandOver, Leaving } from "./leaving.ts";
import { isOpeningSettled, newOpening, type Opening, stopOpening, takeCalls, takeUpdate } from "./opening.ts";
import type { Unnumbered } from "./outbox.ts";
import { RememberedValues } from "./remembered-values.ts";
import { closeInCore, openInCore, type ScreenClientDeps } from "./screen-client-deps.ts";
import type { ScreenSnapshot } from "./screen-phase.ts";
import { ScreenSession } from "./screen-session.ts";
import { ScreenSnapshots } from "./screen-snapshots.ts";

const AGAIN_MS = 500;
/** A tab that was closed or moves to another window waits so long for the answer to what was done in it. */
export const CLOSING_MS = 10_000;
/**
 * A screen that came from another window is drawn in this time, or opened anew. The plugin had answered everything, so silence means
 * that the core did not hand on the question: the other window went on in the session after all.
 */
const ARRIVING_MS = 10_000;
/** One that lasted so long counts as well opened: what ends it later is a new failure. */
const LASTED_MS = 30_000;

/** Files dropped on the screen, another language, news of a plan, and what a viewer asked for with `ScreenHost.tellAround`. */
export type ShellNews = Extract<Unnumbered, { type: "files" | "locale" | "plan" | "around" }>;

type Screened = Extract<WsServerMessage, { type: "screen.changed" }>["payload"];

/**
 * Keeps a described screen open for its tab: opens it, hands on what happens, and opens it again with what it saved when the
 * plugin or the server was restarted.
 */
export class ScreenClient {
  readonly #deps: ScreenClientDeps;
  readonly #snapshots = new ScreenSnapshots();
  #now: Opening | undefined;
  #jobs: readonly FrameJob[] = [];
  #isSeen: boolean | undefined;
  readonly #attempts = new Attempts();
  /** The session before this one, as long as what was typed in it has no other. */
  #left: Left | undefined;
  readonly #leaving: Leaving;
  readonly #remembered: RememberedValues;
  #isClosed = false;
  readonly #lastWords = new LastWords();
  #unsubscribe: () => void = () => undefined;
  #cancelTimer: () => void = () => undefined;

  constructor(deps: ScreenClientDeps) {
    this.#deps = deps;
    this.#leaving = new Leaving(deps.schedule, CLOSING_MS);
    this.#remembered = new RememberedValues(deps);
  }

  /** What to act on; `undefined` while the plugin hears nothing. */
  get session(): ScreenSession | undefined {
    return this.#snapshots.current.phase.kind === "open" ? this.#now?.session : undefined;
  }

  readonly snapshot = (): ScreenSnapshot => this.#snapshots.current;
  readonly subscribe = this.#snapshots.subscribe;

  /**
   * Where fields take what is typed. While the plugin comes back that is the session before: what is typed meanwhile goes into the
   * next one with the rest.
   */
  get typing(): ScreenSession | undefined {
    const left = this.#left instanceof ScreenSession ? this.#left : undefined;
    return this.session ?? (this.#snapshots.current.phase.kind === "opening" ? left : undefined);
  }

  /** Its tab was closed, and nothing of the user waits any more. */
  get isFinished(): boolean {
    return this.#isClosed && this.#now === undefined;
  }

  /** Something typed cannot be sent yet, so the user should not leave the page. */
  get isAhead(): boolean {
    // The window that takes it has it all, or this one goes on with it.
    if (this.#leaving.isAway) return false;
    return isTypedAhead(this.session === undefined ? undefined : this.#now, this.#left);
  }

  /** The page goes away now. */
  sendLast(): void {
    this.session?.flush();
    this.#now?.outbox.sendLast();
    this.#remembered.sendLast();
  }

  /** Whether the user sees the screen now: only then the files that the plugin watches are looked at. */
  seenChanged(isSeen: boolean): void {
    this.#isSeen = isSeen;
    this.#now?.outbox.seen(isSeen);
  }

  /** The page went away and is shown again as it was. */
  comeBack(): void {
    this.#now?.outbox.sayAlive();
  }

  /** `carried`: goes on with the session that another window handed over; `before`: with what `endForNext` answered. */
  start(carried?: CarriedScreen, before: Partial<Ended> = {}): void {
    this.#left = before.left;
    this.#remembered.goAfter(before.stored);
    this.#unsubscribe = this.#deps.client.subscribe((signal) => this.#hear(signal));
    if (carried === undefined) void this.#open();
    else this.#goOnWith(carried);
  }

  /**
   * Lets the plugin answer everything, stops and answers what the other window needs to go on (ADR-0038, amendment of 2026-12-26).
   * `undefined`: the plugin was not reached or still works on something, and nothing has changed.
   */
  handOver(how: HandOver): Promise<HandedOver | undefined> {
    const left = this.#leaving.wait(how, () => this.#goOnIfSettled());
    void this.#remembered.flush();
    this.#goOnIfSettled();
    return left;
  }

  /** It was handed over, but the other window did not take it. */
  stay(): void {
    this.#leaving.take()?.goBack();
  }

  /** The other window has the screen: this one forgets it. */
  release(): void {
    this.#isClosed = true;
    this.#leaving.take();
    this.#leave();
    this.#unsubscribe();
  }

  /** Another version of the plugin is there: ends the session and answers what the next one has to go on with. */
  endForNext(): Ended {
    const carried = this.#takeBack();
    const stored = this.#remembered.end();
    this.release();
    return { left: carried === undefined ? this.#left : leftOf(carried), stored };
  }

  /** Ends the session once the plugin has answered what the user did in it, or will not. `isGone`: the tab stays without it. */
  close(isGone = false): void {
    if (this.#isClosed) return;
    this.#isClosed = true;
    this.#takeBack();
    this.#lastWords.closing(isGone, this.session?.view);
    if (this.session === undefined) this.#finish();
    else {
      this.#cancelTimer();
      this.#cancelTimer = this.#deps.schedule(CLOSING_MS, () => this.#finish());
      void this.#remembered.end();
      this.#goOnIfSettled();
    }
  }

  /** The user wants to try again; `isAnew`: without what the screen saved and remembers. */
  retry(isAnew: boolean): void {
    if (isAnew) this.#deps.host.saveState(null);
    this.#attempts.reset();
    if (isAnew) void this.#beginAnew();
    else void this.#open();
  }

  async #beginAnew(): Promise<void> {
    const problem = await this.resetRemembered();
    if (problem !== null) this.#deps.host.tell({ kind: "notForgotten", reason: problem.message });
  }

  /** The screen begins as its plugin made it, with what it saved for this tab. Answers why it goes on as it was remembered. */
  async resetRemembered(): Promise<ErrorBody | null> {
    if (this.#isClosed) return null;
    // What it still says to remember is no wish of the user any more.
    this.#leave();
    this.#attempts.reset();
    this.#snapshots.enter({ kind: "opening" });
    const problem = await this.#remembered.forget();
    // Meanwhile it was closed, or the server was reached again.
    if (this.#now === undefined) void this.#open();
    return problem;
  }

  /** The user interface broke while it drew the screen. */
  notDrawn(problem: string): void {
    this.#ended({ code: "PLUGIN_ERROR", message: `fdash could not draw this screen: ${problem}` });
  }

  /** The jobs of the plugin, whenever a list of them came. */
  jobsChanged(jobs: readonly FrameJob[]): void {
    this.#jobs = jobs;
    this.#now?.jobs.changed(jobs);
  }

  /** Something around the screen that the plugin hears of. */
  tell(news: ShellNews): void {
    this.#now?.outbox.add(news);
  }

  /** What waited for the plugin to answer everything. */
  #goOnIfSettled(): void {
    if (!this.#isClosed)
      this.#leaving.goIfSettled(
        () => this.#isSettled,
        () => this.#cut(),
      );
    else if (this.#isSettled) this.#finish();
  }

  get #isSettled(): boolean {
    if (this.#snapshots.current.phase.kind === "ended") return true;
    return this.session !== undefined && this.#now !== undefined && isOpeningSettled(this.#now);
  }

  /** Ends the session in this window only. One that ended before goes with what it left. */
  #cut(): Cut {
    const { phase } = this.snapshot();
    const opening = this.#stop();
    this.#snapshots.enter({ kind: "moving" });
    if (opening === undefined)
      return { handed: typedOf(this.#left), goBack: () => this.#snapshots.enter(phase) };
    this.#unsubscribe();
    const screen = opening.session.carried(opening.id, opening.outbox.said);
    return { handed: { screen }, goBack: () => this.start(screen) };
  }

  /** It does not go to another window any more, and ends here. */
  #takeBack(): CarriedScreen | undefined {
    this.#leaving.giveUp();
    const screen = this.#leaving.take()?.handed.screen;
    if (screen !== undefined) closeInCore(this.#deps, screen.session);
    return screen;
  }

  /** The session that another window handed over. */
  #goOnWith(carried: CarriedScreen): void {
    this.#left = leftOf(carried);
    const opening = this.#opening(carried);
    this.#now = opening;
    this.#snapshots.enter({ kind: "moving" });
    opening.outbox.open();
    opening.session.repeat();
    opening.jobs.start();
    this.#waitForDrawing(opening);
  }

  #waitForDrawing(opening: Opening): void {
    this.#cancelTimer = this.#deps.schedule(ARRIVING_MS, () => {
      // The core is not reached: once it is, the plugin is asked.
      if (!opening.outbox.isEmpty) this.#waitForDrawing(opening);
      else this.#again(undefined);
    });
  }

  /** Nobody sees the screen any more: what was not stored is told by fdash. */
  #finish(): void {
    this.#unsubscribe();
    const view = this.#now?.session.view;
    this.#leave();
    for (const news of this.#lastWords.of(view, this.#left)) this.#deps.host.tell(news);
    this.#left = undefined;
  }

  async #open(): Promise<void> {
    this.#leave();
    if (this.#isClosed) return;
    const opening = this.#opening({ session: this.#deps.newId() });
    this.#now = opening;
    this.#snapshots.enter({ kind: "opening" });
    // The core gives them to the plugin with the opening.
    await this.#remembered.ready();
    if (this.#now !== opening) return;
    const opened = await openInCore(this.#deps, opening.id);
    if (this.#now !== opening) return;
    if (opened.ok) {
      opening.outbox.open();
      opening.jobs.start();
    } else if (opened.error.kind === "network") this.#again(undefined);
    else this.#ended(errorBody(opened.error));
  }

  #opening(from: CarriedScreen | { readonly session: string }): Opening {
    return newOpening({
      ...this.#deps,
      from,
      knownJobs: this.#jobs,
      isSeen: this.#isSeen,
      onLost: () => this.#again(undefined),
      onSent: () => this.#goOnIfSettled(),
      onChange: (session) => this.#drawn(session),
    });
  }

  /** Ends the running session here and in the core. */
  #leave(): void {
    const opening = this.#stop();
    if (opening === undefined) return;
    // One that was never drawn has nothing of the user, and what was left before it still waits.
    if (opening.session.view.screen.version > 0) this.#left = opening.session;
    closeInCore(this.#deps, opening.id);
  }

  /** Says and hears nothing more in the running session. */
  #stop(): Opening | undefined {
    this.#cancelTimer();
    const opening = this.#now;
    this.#now = undefined;
    if (opening !== undefined) stopOpening(opening);
    return opening;
  }

  #hear(signal: CoreSignal): void {
    if (signal.type === "resync") this.#now?.session.repeat();
    if (signal.type === "connection") this.#snapshots.tell({ isReached: signal.connected });
    if (signal.type !== "event") return;
    const { message } = signal;
    if (message.type === "plugin.settings.changed" && message.payload.pluginId === this.#deps.pluginId)
      this.#now?.outbox.add({ type: "settings" });
    if (message.type === "screen.changed" && message.payload.session === this.#now?.id)
      this.#changed(message.payload, this.#now);
  }

  #changed({ update, ended }: Screened, opening: Opening): void {
    // The answer to the opening may come later than this, and the user types already.
    opening.outbox.open();
    if (update !== undefined) {
      const taken = takeUpdate(opening, update, this.#left);
      if (!taken.ok) {
        const message = `The plugin describes its screen wrongly: ${taken.problem}`;
        this.#ended({ code: "PLUGIN_ERROR", message });
        return;
      }
      // Something from before a hand-over is no drawing yet.
      if (opening.session.view.screen.version > 0) this.#left = undefined;
      takeCalls(opening, taken.calls, this.#deps.host, this.#remembered, this.#deps.schedule);
    }
    if (ended === undefined || this.#now !== opening) return;
    // The core closed it without an error: nobody was heard of for long, as the computer slept.
    if (ended.error === undefined) this.#again(undefined);
    else this.#failed(ended.error);
  }

  #drawn(session: ScreenSession): void {
    const { view } = session;
    if (session === this.#left && this.#snapshots.current.phase.kind === "opening")
      this.#snapshots.tell({ view });
    if (this.#now?.session !== session || view.screen.version === 0) return;
    if (this.#snapshots.current.phase.kind !== "open") {
      this.#cancelTimer();
      this.#cancelTimer = this.#deps.schedule(LASTED_MS, () => this.#attempts.reset());
    }
    this.#snapshots.tell({ phase: { kind: "open" }, view });
    this.#goOnIfSettled();
  }

  #failed(error: ErrorBody): void {
    const retryAfter = error.details?.retryAfterMs;
    const { kind } = this.#snapshots.current.phase;
    const isDrawn = kind === "open" || kind === "moving";
    // What the plugin did wrong may come again with the same press, so the user has to know of it.
    if (isDrawn && error.details?.tooMany !== undefined)
      this.#now?.session.tell({ kind: "openedAgain", reason: error.message });
    // The process of the plugin ended under a screen that worked, or rests after that.
    if (isDrawn || typeof retryAfter === "number")
      this.#again(error, typeof retryAfter === "number" ? retryAfter : AGAIN_MS);
    else this.#ended(error);
  }

  #again(error: ErrorBody | undefined, ms = AGAIN_MS): void {
    if (this.#isClosed) {
      this.#finish();
      return;
    }
    const waitMs = this.#attempts.next(ms);
    if (this.#attempts.isTooMany && error !== undefined) {
      this.#ended(error);
      return;
    }
    this.#leave();
    this.#snapshots.enter({ kind: "opening" });
    this.#cancelTimer = this.#deps.schedule(waitMs, () => void this.#open());
  }

  #ended(error: ErrorBody | undefined): void {
    if (this.#isClosed) {
      this.#finish();
      return;
    }
    this.#leave();
    const hasState = this.#deps.host.opening().state !== undefined;
    this.#snapshots.end(error, hasState, this.#remembered.isAny());
    this.#goOnIfSettled();
  }
}
