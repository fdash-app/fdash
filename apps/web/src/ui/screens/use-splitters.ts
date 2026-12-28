import type { SplitterKey, SplitterProps } from "@fdash-app/ui-kit";
import {
  afterMove,
  drawnName,
  elementOf,
  type MovableBorder,
  type MovedBorders,
  movedWith,
  type ScreenDescription,
  type ScreenSession,
  type Sizes,
  splitLabel,
} from "@fdash-app/web-core";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useScreenBorders } from "../../features/screens/screens-context.ts";

/** What a splitter needs of the border it moves. */
export type SplitterOf = (sizes: Sizes, border: MovableBorder) => Omit<SplitterProps, "direction">;

/** Within what the plugin may be told. */
const hundredths = (ratio: number) => Math.min(99, Math.max(1, Math.round(100 * ratio) / 100));

/** One press of an arrow moves a border by this many percent. */
const KEY_STEP = 5;

/**
 * The borders in rows and columns that the user may move. Each has one owner: fdash keeps its place as long as the tab is open, or
 * the plugin hears of it at the end and says the place itself.
 */
export function useSplitters(
  screen: ScreenDescription,
  tabId: string,
  session: () => ScreenSession | undefined,
): { readonly moved: MovedBorders; readonly splitterOf: SplitterOf } {
  const { t } = useTranslation();
  const { borders: put, move } = useScreenBorders(tabId);
  const [dragged, setDragged] = useState<MovedBorders>({});
  /** What the plugin was told, until it says how the screen is now. */
  const [told, setTold] = useState<{ readonly moved: MovedBorders; readonly version: number }>();
  const nameOf = (id: string) => drawnName(screen, id);
  const kept = [...screen.elements.values()].flatMap((element): [string, number][] => {
    if (element.type !== "splitter" || element.value !== undefined) return [];
    const share = put[nameOf(element.id)];
    return share === undefined ? [] : [[element.id, share]];
  });
  const waiting = told?.version === screen.version ? told.moved : {};
  const ratiosOf = (borders: readonly MovableBorder[]) =>
    Object.fromEntries(borders.map(({ id, ratio }) => [id, ratio]));
  const settle = (sizes: Sizes, border: MovableBorder) => {
    const all = movedWith(sizes, border);
    const [own, theirs] = [
      all.filter(({ value }) => value === undefined),
      all.filter(({ value }) => value !== undefined),
    ];
    setDragged({});
    if (own.length > 0) move(Object.fromEntries(own.map(({ id, ratio }) => [nameOf(id), ratio])));
    if (theirs.length > 0) setTold({ moved: { ...waiting, ...ratiosOf(theirs) }, version: screen.version });
    for (const one of theirs) session()?.act({ type: "change", id: one.id, value: hundredths(one.ratio) });
  };
  return {
    moved: { ...Object.fromEntries(kept), ...waiting, ...dragged },
    splitterOf: (sizes, border) => {
      const { id, ratio, min, max, value } = border;
      const reset = () => {
        // Only the plugin knows what its own value goes back to.
        if (value === undefined) move({ [nameOf(id)]: undefined });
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
          const next = afterMove(sizes, border, Math.round((1000 * offset) / total) / 10);
          setDragged((before) => ({ ...before, ...ratiosOf(movedWith(next, border)) }));
        },
        onDragEnd: () => {
          if (dragged[id] !== undefined) settle(sizes, border);
        },
        onKey: (key) => (key === "reset" ? reset() : settle(afterMove(sizes, border, byKey[key]), border)),
        onReset: reset,
      };
    },
  };
}
