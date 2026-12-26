import type { VfsPathDto } from "@fdash-app/contracts";
import type { CoreClient } from "@fdash-app/web-core";
import { TextLogic, type TextLayout } from "../../infrastructure/text-logic/text-logic.ts";
import { TextSource } from "../../infrastructure/text-logic/text-source.ts";
import type { TextOption, TextView } from "../../infrastructure/text-logic/text-view.ts";

export interface TextSessionOptions {
  readonly client: CoreClient;
  readonly pluginId: string;
  readonly path: VfsPathDto;
  readonly layout: TextLayout;
  /** Where it was left. */
  readonly byte: number;
  readonly options: Readonly<Record<TextOption, boolean>>;
  readonly onToggle: (option: TextOption) => void;
  readonly onPlace: (byte: number) => void;
}

const now = () => Math.round(performance.now());

/** An open text: tells the shared logic what happened, asks the core for it, and keeps what is to be drawn. */
export class TextSession {
  readonly logic: TextLogic;
  readonly #options: TextSessionOptions;
  readonly #source: TextSource;
  readonly #listeners = new Set<() => void>();
  #view: TextView;
  #wake: ReturnType<typeof setTimeout> | undefined;
  #isEnded = false;
  /** Not in the document now: what comes meanwhile waits, as nothing can be laid out. */
  #isResting = true;

  private constructor(logic: TextLogic, options: TextSessionOptions) {
    this.logic = logic;
    this.#options = options;
    const { client, pluginId, path } = options;
    this.#source = new TextSource({ client, pluginId, path, logic, answered: () => this.#settle() });
    logic.open(options.byte, options.options, now());
    this.#view = logic.settle(now());
    this.#take();
  }

  static async start(options: TextSessionOptions): Promise<TextSession> {
    return new TextSession(await TextLogic.start(options.layout), options);
  }

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  readonly view = (): TextView => this.#view;

  /** Something happened: what follows of it is asked and drawn at once. */
  act<Answer>(tell: (logic: TextLogic) => Answer): Answer {
    const answer = tell(this.logic);
    this.#settle();
    return answer;
  }

  rest(): void {
    this.#isResting = true;
    clearTimeout(this.#wake);
  }

  /** Its lines are in the document (again), where `fitted` tells the logic how much room there is. */
  resume(fitted: (logic: TextLogic) => void): void {
    this.#isResting = false;
    this.act(fitted);
  }

  end(): void {
    this.#isEnded = true;
    clearTimeout(this.#wake);
    this.#source.end();
    this.#listeners.clear();
  }

  #settle(): void {
    if (this.#isEnded || this.#isResting) return;
    this.#view = this.logic.settle(now());
    this.#take();
    for (const listener of this.#listeners) listener();
  }

  #take(): void {
    const { asks, wake, byte } = this.#view;
    for (const ask of asks) {
      if (ask.ask === "range") void this.#source.range(ask);
      else if (ask.ask === "token") void this.#source.token();
      else if (ask.ask === "scan") void this.#source.scan(ask);
      else if (ask.ask === "cancel") this.#source.cancel(ask.id);
      else if (ask.ask === "toggle") this.#options.onToggle(ask.option);
    }
    clearTimeout(this.#wake);
    if (wake !== null) this.#wake = setTimeout(() => this.#settle(), Math.max(0, wake - now()));
    this.#options.onPlace(byte);
  }
}
