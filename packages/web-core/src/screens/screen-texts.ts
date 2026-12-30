import type {
  ErrorBody,
  ScreenElementOf,
  ScreenKeyAct,
  ScreenTextEditNews,
  ScreenTextLine,
  ScreenTextNews,
  ScreenTextViewAct,
} from "@fdash-app/contracts";
import type { ScreenDescription } from "./description.ts";
import { Latest } from "./latest.ts";
import type { Unnumbered } from "./outbox.ts";
import type { ShownFile } from "./shown-file.ts";

/** How a view of a text is: what is told of it once something is seen, and why nothing more of it is read. */
export interface TextNews {
  readonly news?: ScreenTextNews;
  /** Of one that is edited. */
  readonly edit?: ScreenTextEditNews;
  readonly problem?: string;
}

/** An element with a text that fdash draws itself. */
export type TextElement = ScreenElementOf<"textView" | "textEdit">;

/** What came of an act: `null`, or the line that was gone to. */
export type TextAnswer = { readonly result: ScreenTextLine | null } | { readonly error: ErrorBody };

/**
 * Does something with the text it draws; only going to a line has an answer of its own, once it is there. `element`: what the plugin
 * said of the view together with the act, which is perhaps not drawn yet.
 */
export type TextHand = (act: ScreenTextViewAct, element: TextElement) => Promise<TextAnswer> | undefined;

interface Waiting {
  readonly act: ScreenTextViewAct;
  readonly answer: (answer: TextAnswer) => void;
}

/** More are done before a text is drawn only by a mistake of the plugin. */
const MOST_WAITING = 100;

/** A way to a line that is not over, and what ends it. */
interface Way {
  readonly view: number;
  readonly end: (answer: TextAnswer) => void;
}

/** The button or field that the user did something with. `seen`: the drawing they did it in, when that is not the last one. */
export interface ByKey {
  readonly id: string;
  readonly isHeld?: boolean | undefined;
  readonly seen?: number | undefined;
}

/** Something the user did, which is for how the text is once the plugin has answered the message `after`. `seen`: the drawing it is of. */
interface ByUser {
  readonly after: number;
  readonly act: ScreenKeyAct;
  readonly seen: number;
}

const DONE: TextAnswer = { result: null };
const LEFT: TextAnswer = {
  error: { code: "CANCELLED", message: "The screen does not show this text any more" },
};
const refused = async (code: ErrorBody["code"], message: string): Promise<TextAnswer> => ({
  error: { code, message },
});

/** What a button or a field with an act does with its text. */
export const actOf = ({ do: what, directly }: ScreenKeyAct): ScreenTextViewAct =>
  what === "save" && directly === true ? { do: what, directly } : { do: what };

/** The views of texts in a screen, by their numbers: what the plugin does with them, and what it is told of them. */
export class ScreenTexts {
  readonly #say: (message: Unnumbered) => number;
  readonly #shownFile: ShownFile;
  readonly #news = new Latest<TextNews>();
  readonly #told = new Map<string, string>();
  readonly #hands = new Map<number, TextHand>();
  readonly #waiting = new Map<number, Waiting[]>();
  readonly #ways = new Set<Way>();
  #byUser: readonly ByUser[] = [];
  #answers = 0;
  #elements: ScreenDescription["elements"] = new Map();

  constructor(say: (message: Unnumbered) => number, shownFile: ShownFile) {
    this.#say = say;
    this.#shownFile = shownFile;
  }

  /** Tells the plugin how a view is now, when that is another way than before. */
  tell(view: number, news: TextNews): void {
    const key = String(view);
    const told = JSON.stringify(news);
    // Nothing is what the plugin knows of a view before it hears of it.
    if ((this.#told.get(key) ?? "{}") === told) return;
    this.#told.set(key, told);
    if (this.#news.offer(key, news)) this.#send(key, news);
  }

  /** The plugin described its screen, and has answered the messages up to `answers`. */
  answered(answers: number, { elements }: Pick<ScreenDescription, "elements">): void {
    this.#elements = elements;
    this.#answers = answers;
    // Nobody draws a view that left the screen, so nothing comes of what the plugin did with it.
    for (const view of this.#waiting.keys())
      if (this.#elementOf(view) === undefined) this.#waiting.delete(view);
    for (const { view, end } of this.#ways) if (this.#elementOf(view) === undefined) end(LEFT);
    const due = this.#byUser;
    this.#byUser = [];
    for (const one of due) this.actOfUser(one);
    for (const [key, news] of this.#news.answered(answers)) this.#send(key, news);
  }

  /** Somebody draws the view now, until what this answers is called: takes what the plugin did with it before. */
  drawn(view: number, hand: TextHand): () => void {
    this.#hands.set(view, hand);
    const element = this.#elementOf(view);
    if (element !== undefined) {
      const waiting = this.#waiting.get(view) ?? [];
      this.#waiting.delete(view);
      for (const { act, answer } of waiting) void (hand(act, element) ?? Promise.resolve(DONE)).then(answer);
    }
    return () => {
      if (this.#hands.get(view) === hand) this.#hands.delete(view);
    };
  }

  /** Does something with a view of the screen, or keeps it until the view is drawn. */
  act(view: number, act: ScreenTextViewAct): Promise<TextAnswer> {
    const done = this.#begin(view, act);
    return act.do === "goToLine" ? this.#whileShown(view, done) : done;
  }

  #begin(view: number, act: ScreenTextViewAct): Promise<TextAnswer> {
    const element = this.#elementOf(view);
    if (element === undefined) return refused("NOT_FOUND", "The screen does not show this view of a text");
    const hand = this.#hands.get(view);
    if (hand !== undefined) return hand(act, element) ?? Promise.resolve(DONE);
    const waiting = this.#waiting.get(view) ?? [];
    if (waiting.length >= MOST_WAITING) {
      const message = `${String(MOST_WAITING)} acts wait already for this text to be drawn`;
      return refused("VALIDATION_ERROR", message);
    }
    this.#waiting.set(view, waiting);
    if (act.do === "goToLine")
      return new Promise((resolve) => {
        waiting.push({ act, answer: resolve });
      });
    waiting.push({ act, answer: () => undefined });
    return Promise.resolve(DONE);
  }

  /** A text that is out of the screen stands still, and would never say where the way led. */
  #whileShown(view: number, done: Promise<TextAnswer>): Promise<TextAnswer> {
    return new Promise((resolve) => {
      const way: Way = {
        view,
        end: (answer) => {
          this.#ways.delete(way);
          resolve(answer);
        },
      };
      this.#ways.add(way);
      void done.then(way.end);
    });
  }

  /** The user does something with a view. A held key waits for nothing. */
  actOfUser(one: ByUser, isHeld = false): void {
    const { act, after } = one;
    if (after > this.#answers) {
      if (!isHeld) this.#byUser = [...this.#byUser, one];
    }
    // What was for the file before is not for this one, and a text that is gone meanwhile needs nothing any more.
    else if (!this.#shownFile.isAfter(one.seen)) void this.act(act.view, actOf(act));
  }

  #elementOf(view: number): TextElement | undefined {
    for (const element of this.#elements.values())
      if ((element.type === "textView" || element.type === "textEdit") && element.view === view)
        return element;
    return undefined;
  }

  #send(key: string, news: TextNews): void {
    this.#news.sent(key, this.#say({ type: "textView", view: Number(key), ...news }));
  }
}
