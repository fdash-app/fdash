import {
  formatPathText,
  type TextArrivalDto,
  type TextAskDto,
  type TextEncodingDto,
  type TextKeyDoneDto,
  type TextOptionsDto,
  type TextSpanDto,
  type TextToldDto,
  type TextViewDto,
  type VfsPathDto,
} from "@fdash-app/contracts";
import { afterPaint } from "../../infrastructure/after-paint.ts";
import type { TextLogic } from "../../infrastructure/text-logic/text-logic.ts";
import type { TextAnswers, TextReads } from "../../infrastructure/text-logic/text-source.ts";

export interface TextSessionOptions {
  /** The file; `null` for a text in memory. */
  readonly path: VfsPathDto | null;
  /** What answers the questions of the logic. */
  readonly source: (answers: TextAnswers) => TextReads;
  /** Where it was left. */
  readonly byte: number;
  readonly options: TextOptionsDto;
  /** The one that was chosen; `null`: the one that the bytes tell. */
  readonly encoding: TextEncodingDto | null;
  /** What else is known before anything is read. */
  readonly first?: readonly TextToldDto[];
}

/** Who shows the text now. */
export interface TextSessionOwner {
  /** The text stands still at another place than before. */
  readonly onPlace: (byte: number) => void;
  /** The logic failed: the text has to be opened anew. */
  readonly onBroken: (error: unknown) => void;
}

/** An open text: tells the text logic what happened, asks the core for it, and keeps what is to be drawn. */
export class TextSession {
  readonly #logic: TextLogic;
  readonly #source: TextReads;
  /** Who waits to hear that a line was gone to. */
  #arrived: ((arrival: TextArrivalDto) => void) | undefined;
  readonly #listeners = new Set<() => void>();
  #owner: TextSessionOwner | undefined;
  #selectedSince: () => TextSpanDto | null | undefined = () => undefined;
  #view: TextViewDto;
  #byte: number;
  #encoding: TextEncodingDto | null;
  /** Prevents that it goes on by itself. */
  #stop: () => void = () => undefined;
  #isDrawing = false;
  #isEnded = false;
  /** Not seen now: what comes meanwhile waits. */
  #isResting = true;

  /** It begins to read at once: only for a text that somebody waits for. */
  constructor(logic: TextLogic, { path, source, first = [], ...how }: TextSessionOptions) {
    this.#logic = logic;
    this.#byte = how.byte;
    this.#encoding = how.encoding;
    this.#source = source({
      tell: (told) => this.tell(told),
      take: (id, bytes) => this.#run(undefined, () => logic.take(id, bytes)),
    });
    logic.tell({ tell: "open", path: path === null ? null : formatPathText(path), ...how });
    for (const told of first) logic.tell(told);
    const { view, now } = logic.settle();
    this.#view = view;
    this.#follow(now);
  }

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  readonly view = (): TextViewDto => this.#view;

  /** Where it stood still last. */
  get byte(): number {
    return this.#byte;
  }

  /** Something happened: what follows of it is asked and drawn at once. */
  tell(told: TextToldDto): void {
    this.#run(undefined, () => this.#logic.tell(told));
  }

  /** Reads the file in this encoding; `null`: in the one that its bytes tell. */
  readAs(encoding: TextEncodingDto | null): void {
    if (encoding === this.#encoding) return;
    this.#encoding = encoding;
    this.tell({ tell: "encoding", encoding });
  }

  key(chord: string): TextKeyDoneDto {
    return this.#run("notMine", () => this.#logic.key(chord));
  }

  copied(): string {
    return this.#run("", () => this.#logic.copied());
  }

  /** Goes to a line, and answers once it is there or something else came of it. */
  goToLine(line: number): Promise<TextArrivalDto> {
    this.#arrive({ came: "nowhere" });
    if (this.#isEnded) return Promise.resolve({ came: "nowhere" });
    return new Promise((resolve) => {
      this.#arrived = resolve;
      this.tell({ tell: "act", act: { do: "goToLine", line } });
    });
  }

  /** Another text, when it is one in memory. */
  setText(text: string): void {
    this.#source.set?.(text);
  }

  /** Why nothing of the file is read any more; `undefined`: it is. */
  refuse(why: string | undefined): void {
    this.#source.refuse?.(why);
  }

  /** The lines of a block, for a drawing that has them not yet. */
  readonly block = (id: number): string => this.#guarded("", () => this.#logic.block(id));

  /**
   * Its lines are in the document (again), and seen. `selectedSince` says what the user selected there that was not told yet: the
   * browser tells of it only later, and what the logic says in between must not undo it.
   */
  resume(owner: TextSessionOwner, selectedSince = this.#selectedSince): void {
    this.#owner = owner;
    this.#selectedSince = selectedSince;
    this.#isResting = false;
    this.#settle();
  }

  /** It is out of sight: its place is kept at once, and nothing goes on. */
  rest(): void {
    if (this.#isResting) return;
    this.tell({ tell: "left" });
    this.#isResting = true;
    this.#stop();
  }

  /** It failed or its tab was closed: nothing more comes of it. */
  get isEnded(): boolean {
    return this.#isEnded;
  }

  end(): void {
    this.#isEnded = true;
    this.#stop();
    this.#source.end();
    this.#arrive({ came: "nowhere" });
    this.#listeners.clear();
  }

  #arrive(arrival: TextArrivalDto): void {
    const arrived = this.#arrived;
    this.#arrived = undefined;
    arrived?.(arrival);
  }

  #run<Answer>(otherwise: Answer, act: () => Answer): Answer {
    const answer = this.#guarded(otherwise, () => {
      const span = this.#isResting || this.#isDrawing ? undefined : this.#selectedSince();
      if (span !== undefined) this.#logic.tell({ tell: "selected", span });
      return act();
    });
    this.#settle();
    return answer;
  }

  /** A logic that failed once is of no more use, whatever it is told. */
  #guarded<Answer>(otherwise: Answer, act: () => Answer): Answer {
    if (this.#isEnded) return otherwise;
    try {
      return act();
    } catch (error) {
      this.end();
      this.#owner?.onBroken(error);
      return otherwise;
    }
  }

  #settle(): void {
    if (this.#isResting) return;
    // The drawing says what is seen: what follows of that can wait until the user sees it too.
    if (this.#isDrawing) {
      this.#goOn(0);
      return;
    }
    const settled = this.#guarded(undefined, () => this.#logic.settle());
    if (settled === undefined) return;
    this.#view = settled.view;
    this.#guarded(undefined, () => this.#follow(settled.now));
    this.#isDrawing = true;
    try {
      for (const listener of this.#listeners) listener();
    } finally {
      this.#isDrawing = false;
    }
  }

  #do(ask: TextAskDto): void {
    switch (ask.ask) {
      case "read":
        void this.#source.read(ask);
        return;
      case "cancel":
        this.#source.cancel(ask.id);
        return;
      case "token":
        void this.#source.token();
        return;
      default:
        throw new Error(`The text logic asks for something unknown: ${JSON.stringify(ask satisfies never)}`);
    }
  }

  /** What there is to do at once is done piece by piece, and each is painted before the next. */
  #goOn(milliseconds: number): void {
    this.#stop();
    const act = () => this.#run(undefined, () => undefined);
    if (milliseconds <= 0) this.#stop = afterPaint(act);
    else {
      const timer = setTimeout(act, milliseconds);
      this.#stop = () => clearTimeout(timer);
    }
  }

  /** Does what the logic asks for. */
  #follow(now: number): void {
    const { asks, wake, byte, arrival } = this.#view;
    if (arrival !== null) this.#arrive(arrival);
    for (const ask of asks) this.#do(ask);
    this.#stop();
    if (wake !== null) this.#goOn(wake - now);
    if (byte === this.#byte) return;
    this.#byte = byte;
    this.#owner?.onPlace(byte);
  }
}
