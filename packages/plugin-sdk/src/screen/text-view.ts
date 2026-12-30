import type { ScreenTextCounting, ScreenTextNews, ScreenTextRange } from "@fdash-app/contracts";
import { shownText, type Text } from "../text.ts";
import { type AnyTextView, WaitingActs } from "./any-text-view.ts";

/**
 * A view of a text: what the user sees of it, and what the plugin does with it. fdash scrolls, searches and follows the text by itself;
 * the screen is drawn again when something here changes. What the plugin does with a view that is not on the screen waits until it is, but
 * for the way to a line in one that left it.
 */
export interface TextView extends AnyTextView {
  /** The first byte in view; `undefined` until something of the text is seen. */
  readonly place: number | undefined;
  /** The number of the line at the top, while line numbers are shown and it is counted. */
  readonly line: number | undefined;
  /** What the user or `select` selected, in bytes of the file: from the first up to but not including the last. */
  readonly selection: ScreenTextRange | undefined;
  /** While the lines before the one of `goToLine` are counted and that takes long: how far it is in percent, once that is known. */
  readonly counting: ScreenTextCounting | undefined;
  /** Why the text cannot be read now; what is loaded stays. */
  readonly problem: string | undefined;
  /** Ends what is searched or counted, also the way to a line; what was found stays. */
  readonly stopSearch: () => void;
}

/** A view of a text, for `ui.textView`. Make it once, beside the states: `const view = textView(openText(file))`. */
export function textView(text: Text): TextView {
  const acts = new WaitingActs();
  const shown = shownText(text, "textView");
  let news: ScreenTextNews | undefined;
  let problem: string | undefined;
  const view: TextView = {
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
    ...acts.ofAny(),
    stopSearch: acts.plain({ do: "stopSearch" }),
  };
  return acts.makes(view, shown, ({ news: now, problem: why }) => {
    news = now ?? news;
    problem = why;
    if (now !== undefined) shown.hear(now);
  });
}
