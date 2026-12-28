import type { SplitterKey, SplitterProps } from "@fdash-app/ui-kit";
import {
  afterMove,
  drawnName,
  elementOf,
  type MovableBorder,
  type MovedBorders,
  movedWith,
  type ScreenSession,
  type ScreenView,
  type Sizes,
  splitLabel,
} from "@fdash-app/web-core";
import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useScreenBorders } from "../../features/screens/screens-context.ts";

/** What a splitter needs of the border it moves. */
export type SplitterOf = (sizes: Sizes, border: MovableBorder) => Omit<SplitterProps, "direction">;

/** Within what the plugin may be told. */
const hundredths = (ratio: number) => Math.min(99, Math.max(1, Math.round(100 * ratio) / 100));

/** One press of an arrow moves a border by this many percent. */
const KEY_STEP = 5;
/** So long after the last press of a key a plugin hears where the border is, once, as when it is dragged; sooner when it is told anything else. */
const KEYS_END_MS = 400;

/**
 * The borders in rows and columns that the user may move. Each has one owner: fdash keeps its place as long as the tab is open, or
 * the plugin hears of it at the end and says the place itself.
 */
export function useSplitters(
  { screen, places }: ScreenView,
  tabId: string,
  /** Where the places go that the plugin keeps, also while it is away. */
  typing: () => ScreenSession | undefined,
): { readonly moved: MovedBorders; readonly splitterOf: SplitterOf } {
  const { t } = useTranslation();
  const { borders: put, move } = useScreenBorders(tabId);
  const [dragged, setDragged] = useState<MovedBorders>({});
  const nameOf = (id: string) => drawnName(screen, id);
  const kept = [...screen.elements.values()].flatMap((element): [string, number][] => {
    if (element.type !== "splitter" || element.value !== undefined) return [];
    const share = put[nameOf(element.id)];
    return share === undefined ? [] : [[element.id, share]];
  });
  const ratiosOf = (borders: readonly MovableBorder[]) =>
    Object.fromEntries(borders.map(({ id, ratio }) => [id, ratio]));
  const settle = (sizes: Sizes, border: MovableBorder, tell: (id: string, place: number) => void) => {
    const all = movedWith(sizes, border);
    const [own, theirs] = [
      all.filter(({ value }) => value === undefined),
      all.filter(({ value }) => value !== undefined),
    ];
    setDragged({});
    if (own.length > 0) move(Object.fromEntries(own.map(({ id, ratio }) => [nameOf(id), ratio])));
    for (const one of theirs) tell(one.id, hundredths(one.ratio));
  };
  const keysEnd = useRef<ReturnType<typeof setTimeout>>(undefined);
  /** Shows the sizes, which count once the user lets go. */
  const show = (sizes: Sizes, border: MovableBorder) =>
    setDragged((before) => ({ ...before, ...ratiosOf(movedWith(sizes, border)) }));
  return {
    moved: { ...Object.fromEntries([...kept, ...places]), ...dragged },
    splitterOf: (sizes, border) => {
      const { id, ratio, min, max, value, beginning } = border;
      const reset = () => {
        if (value === undefined) move({ [nameOf(id)]: undefined });
        else if (beginning !== undefined && beginning !== (places.get(id) ?? value))
          typing()?.act({ type: "change", id, value: beginning });
      };
      const byKey: Readonly<Record<Exclude<SplitterKey, "reset">, number>> = {
        less: ratio - KEY_STEP,
        more: ratio + KEY_STEP,
        home: min,
        end: max,
      };
      return {
        label: elementOf(screen, id, "splitter")?.label ?? t("screens.border"),
        value: ratio,
        min,
        max,
        valueText: splitLabel(ratio),
        onDrag: (offset, total) => {
          if (total <= 0) return;
          show(afterMove(sizes, border, Math.round((1000 * offset) / total) / 10), border);
        },
        onDragEnd: () => {
          if (dragged[id] === undefined) return;
          settle(sizes, border, (theirs, value) => typing()?.act({ type: "change", id: theirs, value }));
        },
        onKey: (key) => {
          if (key === "reset") {
            reset();
            return;
          }
          settle(afterMove(sizes, border, byKey[key]), border, (theirs, place) =>
            typing()?.moveBorder(theirs, place),
          );
          clearTimeout(keysEnd.current);
          keysEnd.current = setTimeout(() => typing()?.bordersStand(), KEYS_END_MS);
        },
        onReset: reset,
      };
    },
  };
}
