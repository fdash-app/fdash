/** What a text of a screen says about itself, whichever words its plugin has for it. */
import type { ScreenElementOf, ScreenTone } from "@fdash-app/contracts";

export interface TextMeaning {
  /** The heading of what follows. */
  readonly isTitle: boolean;
  /** It counts more than what is around it. */
  readonly isStrong: boolean;
  /** A screen reader says it when it changes. */
  readonly isAnnounced: boolean;
  readonly tone: ScreenTone | undefined;
}

type Said = Pick<ScreenElementOf<"text">, "style" | "tone" | "strong" | "announce">;

/** The one place that knows the words of plugin API 0.7.0, where `style` held one of four things that may go together. */
export const textMeaning = ({ style, tone, strong, announce }: Said): TextMeaning => ({
  isTitle: style === "title",
  isStrong: strong === true || style === "strong",
  isAnnounced: announce === true || style === "status",
  tone: tone ?? (style === "quiet" ? "quiet" : undefined),
});
