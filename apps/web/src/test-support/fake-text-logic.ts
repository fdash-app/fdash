import type { TextKeyDoneDto, TextToldDto, TextViewDto } from "@fdash-app/contracts";
import { vi } from "vitest";
import { TextLogic } from "../infrastructure/text-logic/text-logic.ts";

export const EMPTY_VIEW: TextViewDto = {
  asks: [],
  wake: null,
  byte: 0,
  blocks: [{ id: 1, before: 0 }],
  isBeginning: true,
  show: null,
  wordWrap: true,
  frame: {
    place: [],
    note: null,
    encoding: null,
    numberColumns: 0,
    bar: null,
  },
  news: null,
  arrival: null,
  selected: null,
  current: null,
  found: [],
};

/** The shared logic without its module: remembers what it is told, gives the view it is given, and fails on demand. */
export class FakeTextLogic {
  readonly told: TextToldDto[] = [];
  view: TextViewDto = EMPTY_VIEW;
  now = 1000;
  isBroken = false;

  /** In place of every logic that is started from now on; the last one is the newest. */
  static install(): FakeTextLogic[] {
    const started: FakeTextLogic[] = [];
    vi.spyOn(TextLogic, "prepare").mockReturnValue(undefined);
    vi.spyOn(TextLogic, "start").mockImplementation(async () => {
      const logic = new FakeTextLogic();
      started.push(logic);
      return logic as unknown as TextLogic;
    });
    return started;
  }

  #checked(): void {
    if (this.isBroken) throw new WebAssembly.RuntimeError("unreachable");
  }

  tell(told: TextToldDto): void {
    this.#checked();
    this.told.push(told);
    if (told.tell === "open") this.view = { ...this.view, byte: told.byte };
    if (told.tell === "selected") this.view = { ...this.view, selected: told.span };
  }

  key(chord: string): TextKeyDoneDto {
    this.tell({ tell: "key", chord });
    return "done";
  }

  take(): void {
    this.#checked();
  }

  settle() {
    this.#checked();
    const { view } = this;
    // What is asked and shown is said once.
    this.view = { ...view, asks: [], show: null, arrival: null };
    return { view, now: this.now };
  }

  block(): string {
    return "one\n\u0002two\u0002";
  }

  copied(): string {
    this.#checked();
    return "one";
  }
}
