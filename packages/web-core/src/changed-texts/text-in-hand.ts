/** A text in the page with its steps: which of them the core has, and which the file on the disk. */
import {
  CHANGED_FILE_BODY_LIMIT_BYTES,
  CHANGED_STEP_EXTRA_BYTES,
  CHANGED_STEPS_MAX_BYTES,
  type ChangedStepDto,
  MAX_STEPS_IN_REQUEST,
  type TextEditedDto,
  type TextEncodingDto,
} from "@fdash-app/contracts";
import type { EditLogic, Letters } from "./ports.ts";

/** About what a step takes in a request beside its bytes. */
const STEP_IN_REQUEST = 160;

const sizeOf = ({ came }: ChangedStepDto) => came.length + STEP_IN_REQUEST;
/** What the core counts for them. */
const bytesOf = (steps: readonly ChangedStepDto[]) =>
  steps.reduce((sum, { came }) => sum + (came.length * 3) / 4 + CHANGED_STEP_EXTRA_BYTES, 0);

export class TextInHand {
  readonly #logic: EditLogic;
  readonly #most: number;
  #edited: TextEditedDto | undefined;
  #text = "";
  /** The number that the file on the disk stands for. */
  #saved = 0;
  #savedIn: TextEncodingDto = "utf-8";
  /** From which step on the text has which encoding. */
  #encodings: { readonly number: number; readonly encoding: TextEncodingDto }[] = [];
  #unsent: readonly ChangedStepDto[] = [];
  /** What the steps take that the core has since the save. */
  #sent: { readonly number: number; readonly bytes: number }[] = [];
  /** The save that the first unsent step was made from when it stands for everything since. */
  #wholeFrom: number | undefined;
  #isUntaken = false;

  /** `most`: so many bytes of steps the core keeps. */
  constructor(logic: EditLogic, most = CHANGED_STEPS_MAX_BYTES) {
    [this.#logic, this.#most] = [logic, most];
  }

  /** How the text is; `undefined` until it was opened. */
  get edited(): TextEditedDto | undefined {
    return this.#edited;
  }

  get text(): string {
    return this.#text;
  }

  get last(): number {
    return this.#edited?.lastNumber ?? 0;
  }

  get saved(): number {
    return this.#saved;
  }

  /** The number of the last step that the core has. */
  get sent(): number {
    const [first] = this.#unsent;
    return first === undefined ? this.last : first.number - 1;
  }

  get hasUnsent(): boolean {
    return this.#unsent.length > 0;
  }

  /** The logic failed at the last input, so what was typed there is in the text and in no step. */
  get isUntaken(): boolean {
    return this.#isUntaken;
  }

  /** About the letters of a request with all that the core has not. */
  get unsentSize(): number {
    return this.#unsent.reduce((sum, step) => sum + sizeOf(step), 0);
  }

  /** The bytes that came since. */
  get unsentBytes(): number {
    return bytesOf(this.#unsent);
  }

  /** The core will want one step in the place of all, as it keeps only so many. */
  get isTooMuch(): boolean {
    return this.#sent.reduce((sum, { bytes }) => sum + bytes, this.unsentBytes) > this.#most;
  }

  /** What the steps begin from, for the core. */
  get original(): { readonly original: string; readonly encoding: TextEncodingDto } {
    return { original: this.#edited?.saved ?? "", encoding: this.#savedIn };
  }

  open(file: Letters & { readonly bytes: Uint8Array }, number = 0, steps: readonly ChangedStepDto[] = []) {
    [this.#saved, this.#savedIn] = [number, file.encoding];
    this.#encodings = [];
    [this.#unsent, this.#wholeFrom] = [[], undefined];
    this.#sent = [{ number: steps.at(-1)?.number ?? number, bytes: bytesOf(steps) }];
    this.#note(steps);
    this.#edited = this.#logic.open({ ...file, number, steps });
    this.#text = this.#logic.text();
  }

  typed(text: string, caret: number, composition: number | undefined): void {
    [this.#text, this.#isUntaken] = [text, true];
    this.#take(this.#logic.typed(text, caret, composition));
    this.#isUntaken = false;
  }

  /** Answers where the cursor goes when the text is another one now. */
  turn(what: "undo" | "redo" | "toUtf8"): number | undefined {
    const caret = this.#take(this.#logic.tell({ tell: what }));
    if (caret !== undefined) this.#text = this.#logic.text();
    return caret;
  }

  /** Puts another text in the place of parts of this one, in one step. */
  replace(places: readonly number[], came: string): void {
    this.#take(this.#logic.tell({ tell: "replace", places: [...places], with: came }));
    this.#text = this.#logic.text();
  }

  /** The core has the steps up to this one. */
  taken(number: number): void {
    const [first] = this.#unsent;
    if (first !== undefined && first.number <= number) this.#wholeFrom = undefined;
    this.#sent.push({ number, bytes: bytesOf(this.#unsent.filter((step) => step.number <= number)) });
    this.#unsent = this.#unsent.filter((step) => step.number > number);
  }

  /** The file on the disk has the text as it was after this step. Answers whether the one step that stood for all has to be another one. */
  isSaved(number: number): boolean {
    if (number <= this.#saved || number > this.last) return false;
    this.#savedIn = this.#encodings.findLast((one) => one.number <= number)?.encoding ?? this.#savedIn;
    this.#saved = number;
    this.#sent = this.#sent.filter((one) => one.number > number);
    this.#edited = this.#logic.tell({ tell: "saved", number });
    // It was made from another text than the file has now.
    return this.#wholeFrom !== undefined && this.#wholeFrom !== number;
  }

  /**
   * The step after which the text was that of the file, the last save or a later one; `undefined`: it is a text of somebody else. An older
   * one of its own is somebody else's too, who put it there.
   */
  whichHas(bytes: Uint8Array): number | undefined {
    return this.#logic.stepOf(bytes, this.#saved);
  }

  /** The digest of the text as it was after a step, as the page has it. */
  digestAfter(number: number): string {
    return this.#logic.digestAfter(number);
  }

  /** The core keeps nothing of the text any more: everything since the save has to be sent again, in one step. */
  sendAll(): void {
    [this.#unsent, this.#wholeFrom, this.#sent] = [[], undefined, []];
    if (this.last === this.#saved || this.#edited?.isChanged !== true) return;
    this.#unsent = this.#logic.tell({ tell: "oneStep" }).steps;
    this.#wholeFrom = this.#saved;
  }

  /** Whether what the core has not follows the save, as the first steps of a file have to. */
  get isWhole(): boolean {
    return this.sent === this.#saved || this.#edited?.isChanged !== true;
  }

  /** Somebody else wrote these bytes, and the text stays as a change of them. */
  keepOver(bytes: Uint8Array): void {
    const encoding = this.#edited?.encoding ?? this.#savedIn;
    this.#saved = this.last;
    this.#savedIn = encoding;
    this.#encodings = [];
    [this.#unsent, this.#wholeFrom, this.#sent] = [[], undefined, []];
    this.#take(this.#logic.keepOver(bytes));
  }

  /** The user does not want it any more. */
  forget(): void {
    [this.#edited, this.#unsent, this.#isUntaken] = [undefined, [], false];
  }

  /** As many of the steps that the core has not as one request takes. */
  batch(): readonly ChangedStepDto[] {
    const room = CHANGED_FILE_BODY_LIMIT_BYTES - 16_384;
    let size = 0;
    const end = this.#unsent.findIndex((step, at) => {
      size += sizeOf(step);
      return at > 0 && (size > room || at >= MAX_STEPS_IN_REQUEST);
    });
    return end < 0 ? this.#unsent : this.#unsent.slice(0, end);
  }

  #note(steps: readonly ChangedStepDto[]): void {
    for (const { number, encoding } of steps) if (encoding) this.#encodings.push({ number, encoding });
  }

  #take(edited: TextEditedDto): number | undefined {
    this.#edited = edited;
    this.#note(edited.steps);
    if (edited.steps.length > 0) this.#unsent = [...this.#unsent, ...edited.steps];
    return edited.shown?.caret;
  }
}
