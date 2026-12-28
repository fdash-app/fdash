import type { ErrorCode, ScreenMessage } from "@fdash-app/contracts";
import type { ClientResult } from "../ports/core-client.ts";

const RETRY_MS = 2_000;
/** Something is said so often, so that the core knows that somebody still looks. */
const ALIVE_MS = 45_000;
/** How long the core may wait to hear who looks, when nothing else is said meanwhile. */
const WORD_MS = 1_000;
const MOST_AT_ONCE = 500;

/** Sent again it would be answered the same. */
const IS_FINAL: ReadonlySet<ErrorCode> = new Set(["NOT_FOUND", "VALIDATION_ERROR"]);

/** Runs something later; the answer cancels it. */
export type Schedule = (ms: number, run: () => void) => () => void;

/** A message without its number. */
export type Unnumbered = ScreenMessage extends infer M
  ? M extends ScreenMessage
    ? Omit<M, "n">
    : never
  : never;

/**
 * Numbers the messages of a session and sends them in order, one request at a time. The core passes over numbers it knows,
 * so a request that failed on the way is sent again.
 */
export class Outbox {
  readonly #send: (
    messages: readonly ScreenMessage[],
    isLast?: boolean,
    isSeen?: boolean,
  ) => Promise<ClientResult<unknown>>;
  readonly #schedule: Schedule;
  readonly #onLost: () => void;
  readonly #onRefused: (message: ScreenMessage) => void;
  readonly #onSent: () => void;
  #waiting: ScreenMessage[] = [];
  #n: number;
  /** How many messages go at once; fewer while the core refuses some, until it is known which one. */
  #atOnce = MOST_AT_ONCE;
  #isSending = false;
  /** The last request did not arrive. */
  #hasFailed = false;
  #isOpen = false;
  #isClosed = false;
  /** The page went away: nothing more is sent, until it says that it is there again. */
  #isLeaving = false;
  /** Requests of {@link sendLast} on their way; what is said meanwhile may arrive before them. */
  #leavings = 0;
  /** Whether the user sees the screen; `undefined` until somebody says it. */
  #isSeen: boolean | undefined;
  /** The core has to hear once more that somebody looks. */
  #isWordDue = false;
  #cancelTimer: () => void = () => undefined;
  #cancelWord: () => void = () => undefined;

  /** `onLost`: the core does not know the session any more. `onRefused`: it does not take this message, whenever it is sent. `onSent`: it has taken some. `said`: the last number of the window that had the session before. */
  constructor(
    send: (
      messages: readonly ScreenMessage[],
      isLast?: boolean,
      isSeen?: boolean,
    ) => Promise<ClientResult<unknown>>,
    schedule: Schedule,
    onLost: () => void,
    onRefused: (message: ScreenMessage) => void,
    onSent: () => void = () => undefined,
    said = 0,
  ) {
    this.#n = said;
    this.#send = send;
    this.#schedule = schedule;
    this.#onLost = onLost;
    this.#onRefused = onRefused;
    this.#onSent = onSent;
  }

  /** The session is open: messages may go. Said again it changes nothing. */
  open(): void {
    if (this.#isOpen) return;
    this.#isOpen = true;
    this.#later(ALIVE_MS);
    void this.#go();
  }

  /** The number of the last message. */
  get said(): number {
    return this.#n;
  }

  /** Something waits because the core cannot be reached. */
  get isStuck(): boolean {
    return this.#hasFailed && !this.isEmpty;
  }

  /** The core has taken everything. */
  get isEmpty(): boolean {
    return this.#waiting.length === 0;
  }

  /**
   * The page goes away: all that is left goes at once, also what is on its way, as nobody knows whether that arrives. The core
   * passes over the numbers it has. With nothing left it still hears that the page goes, so that it closes the session soon.
   */
  sendLast(): void {
    if (this.#isClosed) return;
    this.#isLeaving = true;
    this.#leavings += 1;
    void this.#send(this.#waiting.slice(0, MOST_AT_ONCE), true).then(() => {
      this.#leavings -= 1;
      // The core keeps to the last it hears, and that may have been this one, sent again after the page was back.
      if (this.#leavings === 0 && !this.#isLeaving) this.#sayWord();
    });
  }

  /** The page is there again after {@link sendLast}: the core must not close the session. */
  sayAlive(): void {
    this.#isLeaving = false;
    this.#sayWord();
  }

  /**
   * Every request says it. One goes at once when the user comes back to the screen; otherwise it can go with the next message, so
   * that opening a screen beside another one takes no request for it.
   */
  seen(isSeen: boolean): void {
    if (this.#isSeen === isSeen) return;
    const isBack = isSeen && this.#isSeen === false;
    this.#isSeen = isSeen;
    this.#cancelWord();
    if (isBack) this.#sayWord();
    else this.#cancelWord = this.#schedule(WORD_MS, () => this.#sayWord());
  }

  #sayWord(): void {
    this.#isWordDue = true;
    void this.#go();
  }

  close(): void {
    this.#isClosed = true;
    this.#cancelTimer();
    this.#cancelWord();
  }

  /** Answers the number of the message. */
  add(message: Unnumbered): number {
    this.#n += 1;
    this.#waiting.push({ ...message, n: this.#n });
    // What is said in one go leaves in one request.
    void Promise.resolve().then(() => this.#go());
    return this.#n;
  }

  async #go(): Promise<void> {
    if (!this.#isOpen || this.#isClosed || this.#isLeaving || this.#isSending) return;
    if (this.#waiting.length === 0 && !this.#isWordDue) return;
    await this.#request();
  }

  async #request(): Promise<void> {
    this.#isSending = true;
    this.#isWordDue = false;
    this.#cancelWord();
    const messages = this.#waiting.slice(0, this.#atOnce);
    const sent = await this.#send(messages, false, this.#isSeen);
    this.#isSending = false;
    this.#hasFailed = !sent.ok;
    if (this.#isClosed) return;
    if (sent.ok) {
      this.#waiting = this.#waiting.slice(messages.length);
      this.#atOnce = MOST_AT_ONCE;
      this.#later(ALIVE_MS);
      this.#onSent();
      await this.#go();
    } else if (sent.error.kind !== "api" || !IS_FINAL.has(sent.error.code)) this.#later(RETRY_MS);
    else if (sent.error.code === "NOT_FOUND") this.#onLost();
    else {
      if (messages.length > 1) this.#atOnce = Math.ceil(messages.length / 2);
      else this.#passOver(messages[0]);
      await this.#go();
    }
  }

  /** The number of a refused message has to be used, as the plugin's answers are counted: it asks how everything is now. */
  #passOver(refused: ScreenMessage | undefined): void {
    if (refused === undefined || refused.type === "repeat") {
      this.#onLost();
      return;
    }
    this.#waiting = [{ type: "repeat", n: refused.n }, ...this.#waiting.slice(1)];
    this.#onRefused(refused);
  }

  #later(ms: number): void {
    this.#cancelTimer();
    this.#cancelTimer = this.#schedule(ms, () => {
      if (!this.#isSending && !this.#isClosed && !this.#isLeaving) void this.#request();
    });
  }
}
