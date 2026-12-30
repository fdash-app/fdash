import type { ScreenTextEditNews, ScreenTextNews } from "@fdash-app/contracts";
import type { Said } from "./test-session.ts";

type Problem = {
  /** Why it cannot be read or was not saved. */
  readonly problem?: string;
};

/** How a view of a text is. */
export type SeenText = Partial<ScreenTextNews> & Problem;

/** How a text to edit is. */
export type SeenEdit = Problem &
  (
    | Partial<Extract<ScreenTextEditNews, { state: "editing" | "elsewhere" }>>
    | Extract<ScreenTextEditNews, { state: "readOnly" | "tooLarge" }>
  );

/** The number of a view, which its element has. */
interface Shown {
  readonly view: number;
}

/** What fdash tells of a text that is read. */
export const seenText = ({ view }: Shown, { problem, ...news }: SeenText): Said => ({
  type: "textView",
  view,
  news: { place: 0, size: 0, encoding: "utf-8", ...news },
  ...(problem === undefined ? {} : { problem }),
});

/** What fdash tells of a text that is edited. */
export const seenEdit = ({ view }: Shown, { problem, ...news }: SeenEdit): Said => ({
  type: "textView",
  view,
  edit:
    news.state === "readOnly" || news.state === "tooLarge"
      ? { state: news.state }
      : { state: "editing", encoding: "utf-8", lineEnd: "lf", line: 1, column: 1, size: 0, ...news },
  ...(problem === undefined ? {} : { problem }),
});
