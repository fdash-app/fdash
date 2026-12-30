/** What a view of a text that is read and one that is edited have in common. */
import type {
  ScreenKeyAct,
  ScreenMessage,
  ScreenTextLine,
  ScreenTextRange,
  ScreenTextSearch,
  ScreenTextViewAct,
} from "@fdash-app/contracts";
import type { ShownText } from "../text.ts";
import { OvertakenError } from "./overtaken-error.ts";

/** Something to show a text with: what `textView(text)` or `textEdit(text)` answers. */
export interface AnyTextView {
  /** How the search goes, while the element has a `search`. */
  readonly search: ScreenTextSearch | undefined;
  /**
   * Goes to the next match, from the end back to the first one. Given to a button or `onSubmit` as it is (`view.findNext`), it is done by
   * fdash without the plugin, as `findPrevious`, `goToEnd` and all else are that need no choice.
   */
  readonly findNext: () => void;
  readonly findPrevious: () => void;
  /** Goes to a match by its number; the first one is 1, and a larger number than there are is the last one. */
  readonly findMatch: (number: number) => void;
  /** Goes to a byte of the file. */
  readonly goTo: (byte: number) => void;
  /**
   * Goes to a line by its number; the first one is 1, and past the end it is the last one. It answers where that was once the view is
   * there, with `lines`, how many the text has, once all were counted, which is always so at the last one. It rejects with the code
   * `CANCELLED` when the user or the plugin went elsewhere first or the view left the screen, which the user is not told, and with
   * `IO_ERROR` when the line cannot be read. `open` must not wait for it: the view is drawn after it.
   */
  readonly goToLine: (line: number) => Promise<ScreenTextLine>;
  readonly goToEnd: () => void;
  /** Selects bytes of the file; `null` selects nothing. A text that is only read does not go there. */
  readonly select: (range: ScreenTextRange | null) => void;
}

/** How a view is, as fdash tells it. */
type HeardText = Pick<Extract<ScreenMessage, { type: "textView" }>, "news" | "edit" | "problem">;

/** The code of a way to a line that ended early. */
export const CANCELLED = "CANCELLED";

/** Something to do once the view is on the screen. */
interface Waiting {
  readonly act: ScreenTextViewAct;
  readonly answer: (answer: Promise<unknown>) => void;
}

/** What the session has of a view. */
export interface InnerView {
  readonly text: ShownText;
  /** How it is, as fdash told last. */
  readonly hear: (heard: HeardText) => void;
  /** What waits, which is the caller's to send then. */
  take(): readonly Waiting[];
  /** It left the screen: nobody waits for a line of it any more. */
  left(): void;
  /** `onAct`: something waits. */
  listen(onAct: () => void): void;
}
const inner = new WeakMap<AnyTextView, InnerView>();
export function innerView(view: AnyTextView): InnerView {
  const found = inner.get(view);
  if (found !== undefined) return found;
  throw new Error("Only what `textView(text)` or `textEdit(text)` answers can be shown");
}

type KeyAct = Omit<ScreenKeyAct, "view">;
/** The acts that a button or a field can carry, so that fdash does them without the plugin. */
const keyActs = new WeakMap<() => unknown, KeyAct & { readonly view: AnyTextView }>();
/**
 * What fdash does itself in place of the handler, if that is `view.findNext` or another one without a choice. `numberOf` answers the
 * number of its view.
 */
export function keyActOf(
  handler: (() => unknown) | undefined,
  numberOf: (view: AnyTextView) => number,
): ScreenKeyAct | undefined {
  const own = handler && keyActs.get(handler);
  if (own === undefined) return undefined;
  const { view, ...act } = own;
  return { view: numberOf(view), ...act };
}

let isDrawing = false;
/** Runs the author's view, in which nobody makes a view of a text: it would be another one in every drawing. */
export function drawing<T>(view: () => T): T {
  isDrawing = true;
  try {
    return view();
  } finally {
    isDrawing = false;
  }
}

/** What waits for fdash to do it. */
export class WaitingActs {
  readonly #waiting: Waiting[] = [];
  #onAct: () => void = () => undefined;
  /** Those that need no choice. */
  readonly #plain: (KeyAct & { readonly call: () => void })[] = [];

  constructor() {
    if (isDrawing)
      throw new Error("Make a view of a text where the states are made, not while the screen is drawn");
  }

  ask(act: ScreenTextViewAct, answer: Waiting["answer"] = (sent) => void sent.catch(() => undefined)): void {
    this.#waiting.push({ act, answer });
    this.#onAct();
  }

  /** One that needs no choice, so a button can carry it. */
  plain(act: KeyAct): () => void {
    const call = () => this.ask(act);
    this.#plain.push({ ...act, call });
    return call;
  }

  /** What can be done with every text. */
  ofAny(): Omit<AnyTextView, "search"> {
    return {
      findNext: this.plain({ do: "findNext" }),
      findPrevious: this.plain({ do: "findPrevious" }),
      findMatch: (number) => this.ask({ do: "findMatch", number: whole("A match", number, 1) }),
      goTo: (byte) => this.ask({ do: "goTo", byte: whole("A byte", byte, 0) }),
      goToLine: async (line) => {
        const act = { do: "goToLine", line: whole("A line", line, 1) } as const;
        try {
          return (await new Promise<unknown>((resolve) => this.ask(act, resolve))) as ScreenTextLine;
        } catch (error) {
          // Whoever went elsewhere knows that.
          const isElsewhere = error instanceof Error && "code" in error && error.code === CANCELLED;
          throw isElsewhere ? new OvertakenError(error.message, CANCELLED) : error;
        }
      },
      goToEnd: this.plain({ do: "goToEnd" }),
      select: (range) =>
        this.ask({
          do: "select",
          range: range && { from: whole("A byte", range.from, 0), to: whole("A byte", range.to, 0) },
        }),
    };
  }

  /** `view` is what the author gets; the session finds the rest by it. */
  makes<View extends AnyTextView>(view: View, text: ShownText, hear: InnerView["hear"]): View {
    const waiting = this.#waiting;
    inner.set(view, {
      text,
      hear,
      take: () => waiting.splice(0),
      left() {
        const gone = new OvertakenError("The screen does not show this text any more", CANCELLED);
        for (const one of waiting.splice(0))
          if (one.act.do === "goToLine") one.answer(Promise.reject(gone));
          else waiting.push(one);
      },
      listen: (onAct) => {
        this.#onAct = onAct;
      },
    });
    for (const { call, ...act } of this.#plain) keyActs.set(call, { view, ...act });
    return view;
  }
}

export function whole(what: string, number: number, least: number, most?: number): number {
  if (Number.isSafeInteger(number) && number >= least && number <= (most ?? number)) return number;
  const range = most === undefined ? `${least} on` : `${least} to ${most}`;
  throw new RangeError(`${what} is a whole number from ${range}, not ${number}`);
}
