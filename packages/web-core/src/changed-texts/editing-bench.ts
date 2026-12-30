/** Pages that edit one file of a core in memory, for the tests here. */
import type { ChangedFileEventDto, PlanDto, TextEncodingDto } from "@fdash-app/contracts";
import { FakeChangedFiles } from "../testing/fake-changed-files.ts";
import { FakeEditLogic } from "../testing/fake-edit-logic.ts";
import { ChangedText } from "./changed-text.ts";
import { type TextSelection, type TextStage, viewOf } from "./ports.ts";

export const FILE = { rootId: "work", segments: ["notes.txt"] };

/** A clock that moves when it is told to. */
export class Later {
  #now = 0;
  #waiting: { readonly at: number; readonly run: () => void }[] = [];

  readonly schedule = (ms: number, run: () => void): (() => void) => {
    const one = { at: this.#now + ms, run };
    this.#waiting.push(one);
    return () => {
      this.#waiting = this.#waiting.filter((other) => other !== one);
    };
  };

  async pass(ms: number): Promise<void> {
    const end = this.#now + ms;
    for (;;) {
      await settle();
      const [next] = this.#waiting.filter(({ at }) => at <= end).sort((a, b) => a.at - b.at);
      if (next === undefined) break;
      this.#now = next.at;
      this.#waiting = this.#waiting.filter((other) => other !== next);
      next.run();
    }
    this.#now = end;
  }
}

/** Everything that waits only for answers of the core is done. */
export async function settle(): Promise<void> {
  for (let turn = 0; turn < 300; turn++) await Promise.resolve();
}

/** The place that shows the text, as the text area of the browser. */
class Stage implements TextStage {
  shown: string | undefined;
  revealed: TextSelection | undefined;
  isComposing = false;
  #waiting: (() => void)[] = [];

  whenComposed(act: () => void): void {
    if (this.isComposing) this.#waiting.push(act);
    else act();
  }

  composed(): void {
    this.isComposing = false;
    for (const act of this.#waiting.splice(0)) act();
  }

  show(text: string): void {
    this.shown = text;
  }

  reveal(selection: TextSelection): void {
    this.revealed = selection;
  }
}

export interface PageOptions {
  readonly view?: string;
  readonly encoding?: TextEncodingDto;
  readonly byte?: number;
  readonly showsPlans?: boolean;
  /** So many bytes of steps the core keeps. */
  readonly maxSteps?: number;
}

export class Page {
  readonly core: FakeChangedFiles;
  readonly logic = new FakeEditLogic();
  readonly stage = new Stage();
  readonly text: ChangedText;
  readonly plans: PlanDto[] = [];
  /** The one in the preview: like that of the app, it gives way only to a newer plan of the same text. */
  shownPlan: string | undefined;
  readonly #unsubscribe: () => void;
  static #views = 0;
  /** What it told the core to be in use. */
  #inUse: string | undefined;

  constructor(core: FakeChangedFiles, later: Later, options: PageOptions = {}) {
    this.core = core;
    Page.#views += 1;
    const name = options.view ?? "view1";
    this.text = new ChangedText({
      client: core.client,
      logic: this.logic,
      files: core.files,
      path: FILE,
      plugin: "fdash.editor",
      view: viewOf(name, `${Page.#views}`),
      name,
      encoding: options.encoding,
      byte: options.byte ?? 0,
      maxSteps: core.maxSteps,
      schedule: later.schedule,
      preview: (plan, before) => {
        this.plans.push(plan);
        const isFree = [undefined, plan.id, before].includes(this.shownPlan);
        if (options.showsPlans === false || !isFree) return false;
        this.shownPlan = plan.id;
        return true;
      },
      onChange: () => this.#report(),
    });
    this.text.drawn(this.stage);
    this.#unsubscribe = core.subscribe((event: ChangedFileEventDto) => this.text.heard(event));
  }

  get state() {
    return this.text.view().state;
  }

  get notice() {
    return this.text.view().notice?.is;
  }

  /** Types at the end. */
  type(letters: string): void {
    const text = this.text.text + letters;
    this.text.typed({ text, caret: text.length });
  }

  /** The page is gone without having said anything. */
  crash(): void {
    this.#unsubscribe();
    this.text.end();
    this.core.inUse = this.core.inUse.filter((id) => id !== this.#inUse);
  }

  #report(): void {
    // The text tells it first while it is made.
    const id = (this.text as ChangedText | undefined)?.id;
    const others = this.core.inUse.filter((other) => other !== this.#inUse);
    this.core.inUse = id === undefined ? others : [...others, id];
    this.#inUse = id;
  }
}

export async function openedPage(text = "one\n", options: PageOptions = {}) {
  const [core, later] = [new FakeChangedFiles(), new Later()];
  core.write(FILE, text);
  core.maxSteps = options.maxSteps ?? core.maxSteps;
  const page = new Page(core, later, options);
  await settle();
  return { core, later, page };
}
