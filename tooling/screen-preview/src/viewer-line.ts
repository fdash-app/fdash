import type { ScreenUpdate } from "@fdash-app/contracts";
import type { ScreenDefinition } from "@fdash-app/plugin-sdk/screen";
import { ScreenSession } from "@fdash-app/web-core";
import { expect } from "vitest";
import { FakeFiles } from "../../../packages/plugin-sdk/src/testing/fake-files.ts";
import { FakeScreenFiles } from "../../../packages/plugin-sdk/src/testing/fake-screen-files.ts";
import { TestSession } from "../../../packages/plugin-sdk/src/testing/test-session.ts";

const NAMES = ["a.txt", "b.txt", "c.txt"];
const path = (name: string) => ({ rootId: "media", segments: [name] });

/**
 * A user in front of a viewer of the files a, b and c. What they do reaches the plugin at once; what the plugin draws waits until
 * the test lets the user see it.
 */
export class ViewerLine {
  readonly #definition: ScreenDefinition;
  #plugin: TestSession;
  #heard = 0;
  #n = 0;
  #user: ScreenSession;

  private constructor(definition: ScreenDefinition) {
    this.#definition = definition;
    this.#plugin = this.#opened("a.txt");
    this.#user = this.#newUser();
  }

  static async open(definition: ScreenDefinition): Promise<ViewerLine> {
    const line = new ViewerLine(definition);
    await line.see();
    return line;
  }

  #opened(name: string): TestSession {
    const file = { path: path(name), size: 1, modifiedAt: 0 };
    const neighbours = NAMES.map((one) => ({ path: path(one), displayName: one }));
    const index = NAMES.indexOf(name);
    const around = {
      before: neighbours.slice(0, index).reverse(),
      after: neighbours.slice(index + 1),
      index,
      count: NAMES.length,
    };
    const disk = new FakeFiles("media", Object.fromEntries(NAMES.map((one) => [one, "x"])), 0, true);
    return new TestSession(
      this.#definition,
      {},
      { file, around },
      { files: new FakeScreenFiles(disk, true) },
    );
  }

  #newUser(): ScreenSession {
    return new ScreenSession(
      (message) => {
        this.#n += 1;
        this.#plugin.session.receive([{ ...message, n: this.#n }]);
        return this.#n;
      },
      () => undefined,
    );
  }

  /** Lets the plugin do all it can, the clock pass, and nobody see it yet. */
  async work(): Promise<void> {
    await this.#plugin.pass(50);
  }

  #next(): ScreenUpdate | undefined {
    const update = this.#plugin.updates[this.#heard];
    if (update !== undefined) this.#heard += 1;
    return update;
  }

  /** The user sees everything that was drawn, and what that led to. */
  async see(): Promise<void> {
    for (;;) {
      await this.work();
      const update = this.#next();
      if (update === undefined) return;
      expect(this.#user.update(update).ok).toBe(true);
    }
  }

  /** One update never arrives. */
  async lose(): Promise<void> {
    await this.work();
    expect(this.#next()).toBeDefined();
  }

  /** Hands over one update more, but not what it leads to. */
  async seeOne(): Promise<void> {
    await this.work();
    const update = this.#next();
    expect(update).toBeDefined();
    if (update !== undefined) this.#user.update(update);
  }

  /** The plugin ends without an answer and opens again with the file `name`; the user goes on. */
  async crash(name: string): Promise<void> {
    const left = this.#user;
    this.#plugin.session.close();
    this.#plugin = this.#opened(name);
    [this.#heard, this.#n] = [0, 0];
    this.#user = this.#newUser();
    this.#user.goOnFrom(left);
    await this.see();
  }

  #element(label: string) {
    const all = [...this.#user.view.screen.elements.values()];
    const found = all.find((one) => "label" in one && one.label === label);
    if (found === undefined) throw new Error(`The user sees no '${label}'`);
    return found;
  }

  press(label: string, seen?: number): void {
    this.#user.act({ type: "press", id: this.#element(label).id }, seen);
  }

  cursorTo(table: string, at: number): void {
    this.#user.cursorTo(this.#element(table).id, at);
  }

  /** A key moves a border, which the plugin hears of once with the next thing it hears, or as no other key follows. */
  moveBorder(label: string, place: number): void {
    this.#user.moveBorder(this.#element(label).id, place);
  }

  keysEnd(): void {
    this.#user.bordersStand();
  }

  /** Where a border stands. */
  borderAt(label: string): number | undefined {
    const element = this.#element(label);
    const own = element.type === "splitter" ? element.value : undefined;
    return this.#user.view.places.get(element.id) ?? own;
  }

  /** Chooses a card. */
  choose(cards: string, row: string): void {
    this.#user.act({ type: "open", id: this.#element(cards).id, row });
  }

  type(label: string, text: string): void {
    this.#user.change(this.#element(label).id, text);
  }

  enter(label: string): void {
    this.#user.act({ type: "submit", id: this.#element(label).id });
  }

  /** The drawing the user looks at. */
  get version(): number {
    return this.#user.view.screen.version;
  }

  /** What stands in a field. */
  shown(label: string): string {
    const element = this.#element(label);
    const own = element.type === "textField" ? element.value : "";
    return String(this.#user.view.drafts.get(element.id)?.value ?? own);
  }

  /** What the user reads above the screen. */
  get told(): string {
    const banners = [...this.#user.view.screen.elements.values()].flatMap((one) =>
      one.type === "banner" ? [one.text] : [],
    );
    const notices = this.#user.view.notices.map((one) =>
      one.kind === "notStored" ? `${one.label}: ${one.text}` : one.kind,
    );
    return [...banners, ...notices].join("\n");
  }
}
