import type {
  ScreenKeyAct,
  ScreenTextAct,
  ScreenTextCounting,
  ScreenTextLine,
  ScreenTextNews,
  ScreenTextRange,
  ScreenTextSearch,
} from "@fdash-app/contracts";
import { type ShownText, shownText, type Text } from "../text.ts";
import { OvertakenError } from "./overtaken-error.ts";

/**
 * A view of a text: what the user sees of it, and what the plugin does with it. fdash scrolls, searches and follows the text by itself;
 * the screen is drawn again when something here changes. What the plugin does with a view that is not on the screen waits until it is, but
 * for the way to a line in one that left it.
 */
export interface TextView {
  /** The first byte in view; `undefined` until something of the text is seen. */
  readonly place: number | undefined;
  /** The number of the line at the top, while line numbers are shown and it is counted. */
  readonly line: number | undefined;
  /** What the user or `select` selected, in bytes of the file: from the first up to but not including the last. */
  readonly selection: ScreenTextRange | undefined;
  /** How the search goes, while the element has a `search`. */
  readonly search: ScreenTextSearch | undefined;
  /** While the lines before the one of `goToLine` are counted and that takes long: how far it is in percent, once that is known. */
  readonly counting: ScreenTextCounting | undefined;
  /** Why the text cannot be read now; what is loaded stays. */
  readonly problem: string | undefined;
  /**
   * Goes to the next match, from the end back to the first one. Given to a button or `onSubmit` as it is (`view.findNext`), it is done by
   * fdash without the plugin, as `findPrevious`, `stopSearch` and `goToEnd` are.
   */
  readonly findNext: () => void;
  readonly findPrevious: () => void;
  /** Ends what is searched or counted, also the way to a line; what was found stays. */
  readonly stopSearch: () => void;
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
  /** Selects bytes of the file without going there; `null` selects nothing. */
  readonly select: (range: ScreenTextRange | null) => void;
}

/** The code of a way to a line that ended early. */
export const CANCELLED = "CANCELLED";

/** Something to do once the view is on the screen. */
interface Waiting {
  readonly act: ScreenTextAct;
  readonly answer: (answer: Promise<unknown>) => void;
}

/** What the session has of a view. */
export interface InnerView {
  readonly text: ShownText;
  /** How it is, as fdash told last. */
  hear(news: ScreenTextNews | undefined, problem: string | undefined): void;
  /** What waits, which is the caller's to send then. */
  take(): readonly Waiting[];
  /** It left the screen: nobody waits for a line of it any more. */
  left(): void;
  /** Something waits. */
  onAct: () => void;
}
const inner = new WeakMap<TextView, InnerView>();
export function innerView(view: TextView): InnerView {
  const found = inner.get(view);
  if (found === undefined) throw new Error("ui.textView takes what `textView(text)` answers");
  return found;
}

/** The acts that a button or a field can carry, so that fdash does them without the plugin. */
const keyActs = new WeakMap<() => unknown, { readonly view: TextView; readonly do: ScreenKeyAct["do"] }>();
/** What fdash does itself in place of the handler, if that is `view.findNext` or another one without a choice. */
export const keyActOf = (handler: (() => unknown) | undefined) => handler && keyActs.get(handler);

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

/** A view of a text, for `ui.textView`. Make it once, beside the states: `const view = textView(openText(file))`. */
export function textView(text: Text): TextView {
  if (isDrawing)
    throw new Error("Make a view of a text where the states are made, not while the screen is drawn");
  let news: ScreenTextNews | undefined;
  let problem: string | undefined;
  const waiting: Waiting[] = [];
  const ask = (
    act: ScreenTextAct,
    answer: Waiting["answer"] = (sent) => void sent.catch(() => undefined),
  ) => {
    waiting.push({ act, answer });
    own.onAct();
  };
  const own: InnerView = {
    text: shownText(text),
    hear(now, why) {
      news = now ?? news;
      problem = why;
      if (now !== undefined) own.text.hear(now);
    },
    take: () => waiting.splice(0),
    left() {
      const gone = new OvertakenError("The screen does not show this text any more", CANCELLED);
      for (const one of waiting.splice(0))
        if (one.act.do === "goToLine") one.answer(Promise.reject(gone));
        else waiting.push(one);
    },
    onAct: () => undefined,
  };
  const made: TextView = {
    get place() {
      return news?.place;
    },
    get line() {
      return news?.line;
    },
    get selection() {
      return news?.selection;
    },
    get search() {
      return news?.search;
    },
    get counting() {
      return news?.counting;
    },
    get problem() {
      return problem;
    },
    findNext: () => ask({ do: "findNext" }),
    findPrevious: () => ask({ do: "findPrevious" }),
    stopSearch: () => ask({ do: "stopSearch" }),
    findMatch: (number) => ask({ do: "findMatch", number: whole("A match", number, 1) }),
    goTo: (byte) => ask({ do: "goTo", byte: whole("A byte", byte, 0) }),
    async goToLine(line) {
      const act = { do: "goToLine", line: whole("A line", line, 1) } as const;
      try {
        return (await new Promise<unknown>((resolve) => ask(act, resolve))) as ScreenTextLine;
      } catch (error) {
        // Whoever went elsewhere knows that.
        const isElsewhere = error instanceof Error && "code" in error && error.code === CANCELLED;
        throw isElsewhere ? new OvertakenError(error.message, CANCELLED) : error;
      }
    },
    goToEnd: () => ask({ do: "goToEnd" }),
    select: (range) =>
      ask({
        do: "select",
        range: range && { from: whole("A byte", range.from, 0), to: whole("A byte", range.to, 0) },
      }),
  };
  inner.set(made, own);
  for (const name of ["findNext", "findPrevious", "stopSearch", "goToEnd"] as const)
    keyActs.set(made[name], { view: made, do: name });
  return made;
}

export function whole(what: string, number: number, least: number, most?: number): number {
  if (Number.isSafeInteger(number) && number >= least && number <= (most ?? number)) return number;
  const range = most === undefined ? `${least} on` : `${least} to ${most}`;
  throw new RangeError(`${what} is a whole number from ${range}, not ${number}`);
}
