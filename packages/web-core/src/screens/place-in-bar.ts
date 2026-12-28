import type { ScreenElement } from "@fdash-app/contracts";

/** Where the author wants a part of a bar to stand; `undefined`: in sight while there is room. */
export function placeInBar(element: ScreenElement): "always" | "never" | undefined {
  if ("inBar" in element && element.inBar !== undefined) return element.inBar;
  return element.type === "button" && element.rare === true ? "never" : undefined;
}
