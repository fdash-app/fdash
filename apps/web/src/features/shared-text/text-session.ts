import type {
  TextAskDto,
  TextKeyDoneDto,
  TextOptionDto,
  TextOptionsDto,
  TextToldDto,
  TextViewDto,
} from "@fdash-app/contracts";
import { formatPathText } from "@fdash-app/contracts";
import { afterPaint } from "../../infrastructure/after-paint.ts";
import { TextLogic } from "../../infrastructure/text-logic/text-logic.ts";
import { TextSource, type TextSourceOptions } from "../../infrastructure/text-logic/text-source.ts";

export interface TextSessionOptions extends Pick<TextSourceOptions, "client" | "pluginId" | "path"> {
  /** Where it was left. */
  readonly byte: number;
  readonly options: TextOptionsDto;
}

/** Who shows the text now. */
export interface TextSessionOwner {
  readonly onToggle: (option: TextOptionDto) => void;
  /** The text stands still at another place than before. */
  readonly onPlace: (byte: number) => void;
  /** The logic failed: the text has to be opened anew. */
  readonly onBroken: (error: unknown) => void;
}

/** An open text: tells the shared logic what happened, asks the core for it, and keeps what is to be drawn. */
export class TextSession {
  readonly #logic: TextLogic;
  readonly #source: TextSource;
  readonly #listeners = new Set<() => void>();
  #owner: TextSessionOwner | undefined;
  #view: TextViewDto;
  #byte: number;
  /** Prevents that it goes on by itself. */
  #stop: () => void = () => undefined;
  #isDrawing = false;
  #isEnded = false;
  /** Not seen now: what comes meanwhile waits. */
  #isResting = true;

  private constructor(logic: TextLogic, { byte, options, ...file }: TextSessionOptions) {
    this.#logic = logic;
    this.#byte = byte;
    this.#source = new TextSource({
      ...file,
      tell: (told) => this.tell(told),
      take: (id, bytes) => this.#run(undefined, () => logic.take(id, bytes)),
    });
    logic.tell({ tell: "open", path: formatPathText(file.path), byte, options });
    const { view, now } = logic.settle();
    this.#view = view;
    this.#follow(now);
  }

  static async start(options: TextSessionOptions): Promise<TextSession> {
    return new TextSession(await TextLogic.start(), options);
  }

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  readonly view = (): TextViewDto => this.#view;

  /** Something happened: what follows of it is asked and drawn at once. */
  tell(told: TextToldDto): void {
    this.#run(undefined, () => this.#logic.tell(told));
  }

  key(chord: string, inField: boolean): TextKeyDoneDto {
    return this.#run("notMine", () => this.#logic.key(chord, inField));
  }

  copied(): string {
    return this.#run("", () => this.#logic.copied());
  }

  /** The lines of a block, for a drawing that has them not yet. */
  readonly block = (id: number): string => this.#guarded("", () => this.#logic.block(id));

  /** Its lines are in the document (again), and seen. */
  resume(owner: TextSessionOwner): void {
    this.#owner = owner;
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
    this.#listeners.clear();
  }

  #run<Answer>(otherwise: Answer, act: () => Answer): Answer {
    const answer = this.#guarded(otherwise, act);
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
      case "toggle":
        this.#owner?.onToggle(ask.option);
        return;
      default:
        throw new Error(`The text logic asks for something unknown: ${JSON.stringify(ask satisfies never)}`);
    }
  }

  /** What there is to do at once is done piece by piece, and each is painted before the next. */
  #goOn(milliseconds: number): void {
    this.#stop();
    const act = () => this.#settle();
    if (milliseconds <= 0) this.#stop = afterPaint(act);
    else {
      const timer = setTimeout(act, milliseconds);
      this.#stop = () => clearTimeout(timer);
    }
  }

  /** Does what the logic asks for. */
  #follow(now: number): void {
    const { asks, wake, byte } = this.#view;
    for (const ask of asks) this.#do(ask);
    this.#stop();
    if (wake !== null) this.#goOn(wake - now);
    if (byte === this.#byte) return;
    this.#byte = byte;
    this.#owner?.onPlace(byte);
  }
}
