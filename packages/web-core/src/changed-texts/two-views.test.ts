import { expect, it } from "vitest";
import { FILE, openedPage, Page, settle } from "./editing-bench.ts";

/** A limit of the steps that is reached. */
const MAX_STEPS = 700;

/** A small generator, so that a failure can be repeated by its number. */
const dice = (seed: number) => {
  let state = seed;
  return (sides: number) => {
    state = (Math.imul(state, 1_103_515_245) + 12_345) & 0x7fffffff;
    return (state >> 8) % sides;
  };
};

const TURNS = 40;

/** Two views of one file, and whatever a user, another program, the line and the core can do, also between a request and its answer. */
class TwoViews {
  readonly #roll: (sides: number) => number;
  readonly #opened: Awaited<ReturnType<typeof openedPage>>;
  readonly #names: readonly [string, string];
  readonly pages: [Page, Page];
  /** The letters that are nowhere given up by the user, nor in the file yet. */
  readonly #live = new Set<string>();
  /** Every text that a page has shown or another program written, and every one that the file has had. */
  readonly #shown = new Set<string>();
  readonly #files = new Set<string>();
  #next = 0;
  /** What another program wrote, until it is seen in a page or the user decides against it. */
  #foreign: string | undefined;
  #isKeeping = false;
  readonly log: string[] = [];
  /** What was wrong between two turns. */
  readonly #wrong: string[] = [];

  constructor(seed: number, opened: Awaited<ReturnType<typeof openedPage>>) {
    this.#roll = dice(seed);
    this.#opened = opened;
    // One stored layout in two windows gives both the same name.
    this.#names = ["view1", seed % 4 === 0 ? "view1" : "view2"];
    this.pages = [opened.page, new Page(opened.core, opened.later, { view: this.#names[1] })];
    const { core } = opened;
    core.hasPreview = this.#roll(3) === 0;
    const end = core.end.bind(core);
    core.end = (id, ended) => {
      // The user chose their own text in the place of what was kept.
      if (ended !== "saved" && this.#isKeeping) {
        this.#giveUp(core.textOf(FILE) ?? "");
        this.#isKeeping = false;
      }
      end(id, ended);
    };
    this.#note();
  }

  async turn(): Promise<void> {
    if (this.#roll(4) === 0) {
      const [first, then] = [this.#roll(3), this.#roll(8)];
      let left = first;
      this.#opened.core.beforeAnswer = () => {
        if (left-- > 0) return;
        this.#opened.core.beforeAnswer = undefined;
        this.#meanwhile(then);
      };
    }
    const what = this.#roll(16);
    if (what < 8) this.#meanwhile(what);
    else await this.#act(what);
    if (this.#roll(2) === 0) await settle();
    this.#note();
  }

  /** What can happen at any moment. */
  #meanwhile(what: number): void {
    const { core } = this.#opened;
    const at = this.#roll(2);
    const page = this.pages[at as 0 | 1];
    this.log.push(`${what}${"ab"[at]}'`);
    if (what < 4) this.#type(page);
    else if (what === 4) this.#save(page);
    else if (what === 5) core.runSaves(this.#roll(4) === 0 ? "failed" : undefined);
    else if (what === 6) {
      this.#foreign = `F${this.#next++}\n`;
      this.#shown.add(this.#foreign);
      core.write(FILE, this.#foreign);
      if (this.#roll(2) === 0) page.text.lookAgain();
    } else core.expirePlans();
    this.#note();
  }

  async #act(what: number): Promise<void> {
    const { core, later } = this.#opened;
    const at = this.#roll(2) as 0 | 1;
    const page = this.pages[at];
    this.log.push(`${what}${"ab"[at]}`);
    if (what === 8) core.lostAnswers = this.#roll(3);
    else if (what === 9) {
      core.isAway = !core.isAway;
      if (!core.isAway) {
        if (this.#roll(2) === 0) core.restart();
        for (const one of this.pages) one.text.connected();
      }
    } else if (what === 10) {
      this.#giveUp(page.text.text);
      void page.text.discard();
    } else if (what === 11 || what === 12) this.#answer(page);
    else if (what === 13) {
      const before = page.text.text;
      page.text.turn(this.#roll(3) === 0 ? "redo" : "undo");
      if (page.text.text !== before) this.#giveUp(before);
    } else if (what === 14) await this.#leave(at);
    else await later.pass(this.#roll(4_000));
  }

  #type(page: Page): void {
    const letter = String.fromCharCode(0x100 + this.#next++);
    page.type(letter);
    if (page.text.text.includes(letter)) this.#live.add(letter);
  }

  #save(page: Page): void {
    const { core } = this.#opened;
    const texts = new Set([page.text.text]);
    // With nothing to save the answer says no more than that the page has the file as it was.
    const files = new Set(page.text.isUnsaved ? [core.read(FILE)] : this.#files);
    this.#saves.push({ page, texts, files });
    void page.text.save(this.#roll(3) > 0).then((isSaved) => {
      files.add(core.read(FILE));
      texts.add(page.text.text);
      if (isSaved && ![...texts].some((text) => files.has(text)))
        this.#wrong.push(`said to be saved: ${JSON.stringify([[...texts], [...files]])}`);
    });
  }

  readonly #saves: {
    readonly page: Page;
    readonly texts: Set<string>;
    readonly files: Set<string | undefined>;
  }[] = [];

  #answer(page: Page): void {
    const acts = page.text.view().acts;
    const act = acts[this.#roll(Math.max(acts.length, 1))];
    if (act === undefined) return;
    this.log.push(act);
    if (act === "discard" || act === "load") this.#giveUp(page.text.text);
    if (act === "keep") [this.#isKeeping, this.#foreign] = [true, undefined];
    page.text.answer(act);
  }

  /** The tab goes to another window, or the page is loaded again. */
  async #leave(at: 0 | 1): Promise<void> {
    const { core, later } = this.#opened;
    const page = this.pages[at];
    if (this.#roll(2) === 0) {
      const isKept = page.text.keep();
      await settle();
      const answer = await Promise.race([isKept, Promise.resolve(false)]);
      if (!answer || !page.text.isKept) return;
      this.log.push("moved");
    } else {
      // That the line broke just now is what no page can know.
      if (page.text.isAtRisk || core.isAway) return;
      page.text.leave(19_000);
      this.log.push("left");
    }
    page.crash();
    // Nobody types into a page that is gone.
    core.beforeAnswer = undefined;
    if (this.#roll(2) === 0) await settle();
    this.pages[at] = new Page(core, later, { view: this.#names[at] });
  }

  #giveUp(text: string): void {
    for (const letter of text) this.#live.delete(letter);
  }

  #note(): void {
    const { core } = this.#opened;
    const file = core.read(FILE) ?? "";
    this.#giveUp(file);
    this.#files.add(file);
    for (const { text } of this.pages) {
      this.#shown.add(text.text);
      const { notice } = text.view();
      if (notice?.is === "notSaved" && notice.why?.includes("is not known here") === true)
        this.#wrong.push(`the page did not know the step that it wanted to save: ${notice.why}`);
    }
    for (const { page, texts, files } of this.#saves) {
      texts.add(page.text.text);
      files.add(file);
    }
    const kept = core.textOf(FILE);
    if (kept !== undefined && !this.#shown.has(kept)) this.#wrong.push(`kept, but never shown: ${kept}`);
    if (!this.#shown.has(file)) this.#wrong.push(`written, but never shown: ${file}`);
    if (this.#foreign !== undefined && !file.startsWith(this.#foreign))
      this.#wrong.push(`${this.#foreign} of another program was replaced unasked`);
  }

  /** Everything that is wrong once nothing is under way. `canWait`: what was typed may still be on its way to the core. */
  async wrong(canWait: boolean): Promise<readonly string[]> {
    await settle();
    this.#note();
    const { core } = this.#opened;
    const [file, kept] = [core.read(FILE) ?? "", core.textOf(FILE) ?? ""];
    const lost = [...this.#live].filter((letter) => {
      if (file.includes(letter) || kept.includes(letter)) return false;
      return !this.pages.some(
        (page) => page.text.text.includes(letter) && (page.text.isAtRisk || (canWait && page.text.isUnsent)),
      );
    });
    const untrue = this.pages.filter(
      ({ text, state }) => state === "editing" && !text.isUnsaved && !this.#files.has(text.text),
    );
    return [
      ...this.#wrong,
      // The page and the core would have to make another text of the same steps, which nothing here does.
      ...core.refused.filter((reason) => reason === "textDiffers"),
      ...lost.map((letter) => `lost: ${letter}, ${this.#told()}`),
      ...untrue.map(({ text }) => `not said to be unsaved: ${text.text}`),
    ];
  }

  #told(): string {
    const pages = this.pages.map(({ text, state, notice }) => [text.text, state, notice, text.isAtRisk]);
    return JSON.stringify({
      pages,
      kept: this.#opened.core.textOf(FILE),
      file: this.#opened.core.read(FILE),
    });
  }

  /** The line is good again, the user answers what is asked and saves: the file has the text of the page. */
  async finish(): Promise<unknown> {
    const { core, later } = this.#opened;
    core.beforeAnswer = undefined;
    [core.isAway, core.lostAnswers] = [false, 0];
    for (const { text } of this.pages) text.connected();
    await later.pass(40_000);
    core.runSaves();
    await later.pass(5_000);
    const wrong = await this.wrong(false);
    const [page, other] = this.pages;
    let [answer, typed]: unknown[] = [false, ""];
    // Each thing that the other view did is one more to ask about, and one is known only once something is typed.
    for (let round = 0; round < 6 && answer !== true; round++) {
      const [first, last] = [0, -1].map((at) => page.text.view().acts.at(at));
      const act = last === "keep" ? last : first;
      if (act === "keep") [this.#isKeeping, this.#foreign] = [true, undefined];
      this.log.push(`end ${act}`);
      if (act !== undefined) {
        page.text.answer(act);
        await later.pass(20_000);
      }
      if (page.state !== "editing") continue;
      this.#type(page);
      this.#note();
      typed = page.text.text;
      const isSaved = page.text.save(true);
      for (let end = 0; end < 3; end++) {
        await later.pass(5_000);
        core.runSaves();
      }
      await settle();
      answer = await Promise.race([isSaved, Promise.resolve("no answer")]);
      if (answer !== true) expect([answer, page.notice === undefined]).toEqual([false, false]);
    }
    expect([answer, core.read(FILE), page.text.text, page.notice]).toEqual([true, typed, typed, undefined]);
    other.text.lookAgain();
    await later.pass(5_000);
    const isTold = other.text.text === typed || other.notice !== undefined;
    return [[...wrong, ...(await this.wrong(false))], isTold];
  }
}

const SEEDS = 400;
const FIRST = 1;

it("whatever happens to two views, each letter is in the file, kept, or in a page that says so", async () => {
  for (let seed = FIRST; seed < FIRST + SEEDS; seed++) {
    const views = new TwoViews(seed, await openedPage("one\n", { maxSteps: MAX_STEPS }));
    const told = () => [seed, views.log.join(" ")];
    for (let turn = 0; turn < TURNS; turn++) {
      await views.turn();
      if (turn % 3 === 0) expect([await views.wrong(true), told()]).toEqual([[], told()]);
    }
    const end = await views.finish().catch((error: unknown) => String(error));
    expect([end, told()]).toEqual([[[], true], told()]);
  }
}, 600_000);
