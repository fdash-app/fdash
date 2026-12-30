import { scrollToLetter } from "./text-edit-place.ts";

/** A part of the text, in units of UTF-16; the cursor when both are the same. */
export interface TextEditSelection {
  readonly from: number;
  readonly to: number;
}

export interface TextEditInput {
  /** The whole text; every line end is a line feed. */
  readonly text: string;
  /** Where the cursor is. */
  readonly caret: number;
  /** The same number for all inputs of the letters that are being composed, such as a word on a phone. */
  readonly composition?: number;
}

export interface TextEditEvents {
  readonly input: (input: TextEditInput) => void;
  readonly undo: () => void;
  readonly redo: () => void;
}

/**
 * How many lines the browser puts in as if they were typed. It draws only what changes then, in some milliseconds, but takes some
 * for each line, and a long paste seconds. All at once it draws the whole text again, which is the same for any number of lines.
 */
const MOST_TYPED_LINES = 100;

/** How many times a text was drawn anew, in any area. */
let drawings = 0;

/**
 * To be called before all lines of an area are made again. Chromium looks the style of each new line up among those of all lines before,
 * also of ones that are gone, until it cleans up: 18,000 lines took 2 to 11 s, longer each time. A property that nothing else uses, with
 * another value each time, makes it a new style to look up, and it takes under 2 s always.
 */
function drawAnew(area: HTMLTextAreaElement): void {
  drawings += 1;
  area.style.setProperty("--drawing", String(drawings));
}

/** What a text area does that is edited: what it tells of inputs, and how another text gets into it. */
export class TextEditControl {
  readonly #area: HTMLTextAreaElement;
  #events: TextEditEvents | undefined;
  #compositions = 0;
  #isComposing = false;
  /** The text is changed from here, which is nothing that the user did. */
  #isShowing = false;
  #waiting: (() => void)[] = [];

  /** What is selected is marked, so it matters also while the focus is elsewhere, as in the field of a search. */
  isMarked = false;

  /** Shows the first text. */
  constructor(area: HTMLTextAreaElement, text: string) {
    this.#area = area;
    if (area.value === text) return;
    drawAnew(area);
    area.value = text;
    area.setSelectionRange(0, 0);
  }

  get area(): HTMLTextAreaElement {
    return this.#area;
  }

  /** Tells what is done with the text; returns a function that ends it. */
  start(events: TextEditEvents): () => void {
    const area = this.#area;
    this.#events = events;
    const stop = new AbortController();
    const on = <Name extends keyof HTMLElementEventMap>(
      name: Name,
      act: (event: HTMLElementEventMap[Name]) => void,
    ) => area.addEventListener(name, act, { signal: stop.signal });
    on("beforeinput", (event) => this.#beforeInput(event));
    on("input", () => {
      if (!this.#isShowing) this.#tell();
    });
    on("paste", (event) => this.#paste(event));
    // A keyboard may have changed the text without an input.
    on("blur", () => this.#tell());
    on("compositionstart", () => {
      this.#compositions++;
      this.#isComposing = true;
    });
    on("compositionend", () => this.#composed());
    const stopSizes = this.#followSize();
    return () => {
      stop.abort();
      stopSizes();
      this.#events = undefined;
      this.#waiting = [];
    };
  }

  /** The keyboard of a phone takes room away, and the cursor may be there. */
  #followSize(): () => void {
    if (typeof ResizeObserver === "undefined") return () => undefined;
    let height = this.#area.clientHeight;
    const sizes = new ResizeObserver(() => {
      const { clientHeight } = this.#area;
      if (clientHeight < height) this.stayInView();
      height = clientHeight;
    });
    sizes.observe(this.#area);
    return () => sizes.disconnect();
  }

  #beforeInput(event: InputEvent): void {
    const { inputType } = event;
    if (inputType !== "historyUndo" && inputType !== "historyRedo") return;
    event.preventDefault();
    if (inputType === "historyUndo") this.#events?.undo();
    else this.#events?.redo();
  }

  /** A long text is put in here, as the browser takes seconds for it. */
  #paste(event: ClipboardEvent): void {
    const text = event.clipboardData?.getData("text/plain").replace(/\r\n?/g, "\n") ?? "";
    if (this.#area.readOnly || lineEnds(text) <= MOST_TYPED_LINES) return;
    event.preventDefault();
    this.type(text);
  }

  #tell(): void {
    const { value: text, selectionEnd: caret } = this.#area;
    const composition = this.#isComposing ? { composition: this.#compositions } : {};
    this.#events?.input({ text, caret, ...composition });
  }

  /** The letters are done: they are told before anything else may change the text. */
  #composed(): void {
    this.#tell();
    this.#isComposing = false;
    const waiting = this.#waiting;
    this.#waiting = [];
    // Some browsers write the letters into the text only after this event.
    if (waiting.length > 0) setTimeout(() => this.#afterLast(waiting));
  }

  #afterLast(waiting: readonly (() => void)[]): void {
    if (this.#events === undefined) return;
    this.#tell();
    for (const act of waiting) this.whenComposed(act);
  }

  whenComposed(act: () => void): void {
    if (!this.#isComposing) {
      act();
      return;
    }
    this.#waiting.push(act);
    // The keyboard of a phone composes the word at the cursor for as long as it is there.
    this.#area.blur();
    this.focus();
  }

  show(text: string, selection: TextEditSelection): void {
    const area = this.#area;
    const before = area.value;
    const most = Math.min(before.length, text.length);
    let start = 0;
    while (start < most && before.charCodeAt(start) === text.charCodeAt(start)) start++;
    let end = 0;
    while (
      end < most - start &&
      before.charCodeAt(before.length - 1 - end) === text.charCodeAt(text.length - 1 - end)
    )
      end++;
    if (start < before.length - end || start < text.length - end) {
      this.#isShowing = true;
      this.#put(text.slice(start, text.length - end), start, before.length - end);
      this.#isShowing = false;
      // Whatever the browser made of it.
      if (area.value !== text) {
        drawAnew(area);
        area.value = text;
      }
    }
    this.reveal(selection);
  }

  reveal({ from, to }: TextEditSelection): void {
    this.#area.setSelectionRange(from, to);
    scrollToLetter(this.#area, from);
  }

  /** Scrolls to the cursor, or to what is marked, when it went out of sight and the user is there. */
  stayInView(): void {
    const area = this.#area;
    if (this.isMarked) scrollToLetter(area, area.selectionStart);
    else if (area.ownerDocument.activeElement === area) scrollToLetter(area, area.selectionEnd);
  }

  /** Writes a text in the place of what is selected, as if the user had typed it. */
  type(text: string): void {
    const { selectionStart: from, selectionEnd: to } = this.#area;
    const at = from + text.length;
    this.#isShowing = true;
    this.#put(text, from, to);
    this.#isShowing = false;
    this.reveal({ from: at, to: at });
    this.#tell();
  }

  #put(text: string, from: number, to: number): void {
    const area = this.#area;
    const isShort = lineEnds(text) + lineEnds(area.value.slice(from, to)) <= MOST_TYPED_LINES;
    if (isShort && area.ownerDocument.activeElement === area) {
      area.setSelectionRange(from, to);
      if (this.#typeInBrowser(text)) return;
    }
    drawAnew(area);
    area.setRangeText(text, from, to, "preserve");
  }

  /** Deprecated without anything in its place, and every browser has it: the one way to change a part without drawing the rest again. */
  #typeInBrowser(text: string): boolean {
    const { ownerDocument: page } = this.#area;
    if (typeof page.execCommand !== "function") return false;
    return text === "" ? page.execCommand("delete") : page.execCommand("insertText", false, text);
  }

  get selection(): TextEditSelection {
    return { from: this.#area.selectionStart, to: this.#area.selectionEnd };
  }

  focus(): void {
    this.#area.focus({ preventScroll: true });
  }
}

function lineEnds(text: string): number {
  let count = 0;
  for (let at = text.indexOf("\n"); at !== -1; at = text.indexOf("\n", at + 1)) count++;
  return count;
}
