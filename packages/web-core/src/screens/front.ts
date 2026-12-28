import { arranged, isCovered } from "./arrangement.ts";
import { childrenOf, elementOf, type ScreenDescription } from "./description.ts";
import { standBeside } from "./room.ts";

/**
 * The elements that keys may act on in a tab of this width, in the order they are read: those of the open dialog, else of the details that
 * lie over the screen, else of the screen. In a narrow tab a split shows either its details or what they belong to, and the footer
 * goes with what is covered. The one place that says what is in front.
 */
export function inFront(screen: ScreenDescription, widthInRem: number): ReadonlySet<string> {
  const { dialog, covering } = arranged(screen);
  const over = dialog ?? covering.at(-1);
  const isFooterAway = over === undefined && isCovered(screen, widthInRem);
  const found = new Set<string>();
  const add = (ids: readonly string[]) => {
    for (const id of ids) {
      const element = screen.elements.get(id);
      if (element === undefined || (isFooterAway && element.type === "footer")) continue;
      found.add(id);
      if (element.type !== "split" || standBeside(widthInRem)) add(childrenOf(element));
      else if (element.details?.open === true) add(childrenOf({ ...element, main: [] }));
      else add(element.main);
    }
  };
  add(over === undefined ? (elementOf(screen, "root", "screen")?.children ?? []) : [over]);
  return found;
}
