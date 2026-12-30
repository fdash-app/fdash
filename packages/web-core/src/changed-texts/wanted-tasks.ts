/** What is to be asked of the core beside steps and saves, and above all what the user gave up. */
import { TASKS, type Task } from "./core-news.ts";
import type { NoticeAct } from "./text-notice.ts";
import type { TextStanding } from "./text-standing.ts";
import { Waiting } from "./waiting.ts";

/** What gives a text up: the user's own, or the one of another time that is shown. */
export type Wish = "discard" | "load";

/** The answers to a notice that are tasks. */
const TASK_OF: Partial<Record<NoticeAct, Task>> = {
  goOn: "claim",
  editHere: "claim",
  load: "load",
  discard: "discard",
  keep: "own",
};

export const taskOf = (act: NoticeAct): Task | undefined => TASK_OF[act];
export const isWish = (task: Task): task is Wish => task === "discard" || task === "load";

export class WantedTasks {
  readonly #now: TextStanding;
  readonly #tasks = new Set<Task>();
  readonly #discarded = new Waiting();
  /** The user gave up a text that is not shown any more, which goes as the next thing. */
  isLettingGo = false;

  constructor(standing: TextStanding) {
    this.#now = standing;
  }

  get isEmpty(): boolean {
    return this.#tasks.size === 0;
  }

  get next(): Task | undefined {
    return TASKS.find((task) => this.#tasks.has(task));
  }

  add(task: Task): void {
    this.#tasks.add(task);
  }

  /** The user chose it, which takes the place of what they chose before. */
  choose(task: Task): void {
    for (const other of Object.values(TASK_OF)) this.#tasks.delete(other);
    if (isWish(task)) this.#giveUp();
    this.add(task);
  }

  /** It is done now. Answers whether it still can be: what the user gave up may not be there any more, and their letters in its place. */
  begin(task: Task): boolean {
    this.#tasks.delete(task);
    if (!isWish(task) || this.#now.isDropping || this.#now.state === "watching") return true;
    this.isOver(false);
    return false;
  }

  /** Answers whether the text was discarded, once that is known. */
  whenDiscarded(): Promise<boolean> {
    return this.#discarded.wait();
  }

  /** Something else did not work, so what the user gave up stays. */
  failed(): void {
    if (!this.isLettingGo) this.isOver(false);
  }

  /**
   * What the user gave up is gone, or stays. Done much later they would not expect it any more, however often they asked, and the text is
   * theirs to type in again.
   */
  isOver(isDiscarded: boolean): void {
    for (const wish of TASKS.filter(isWish)) this.#tasks.delete(wish);
    if (this.#now.isDropping) [this.#now.state, this.#now.isDropping] = ["editing", false];
    this.#discarded.answer(isDiscarded);
  }

  /** From now on nothing is typed into it that would go unseen. */
  #giveUp(): void {
    const now = this.#now;
    now.givenUp = now.watched?.file;
    if (now.state === "editing") [now.state, now.isDropping] = ["opening", true];
  }
}
