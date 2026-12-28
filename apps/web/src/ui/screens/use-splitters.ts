import type { SplitterKey, SplitterProps } from "@fdash-app/ui-kit";
import {
  afterMove,
  drawnName,
  elementOf,
  type MovableBorder,
  type MovedBorders,
  movedWith,
  type ScreenView,
  type Sizes,
  splitLabel,
} from "@fdash-app/web-core";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useScreenBorders } from "../../features/screens/screens-context.ts";

/** What a splitter needs of the border it moves. */
export type SplitterOf = (sizes: Sizes, border: MovableBorder) => Omit<SplitterProps, "direction">;

/** Within what the plugin may be told. */
const hundredths = (ratio: number) => Math.min(99, Math.max(1, Math.round(100 * ratio) / 100));

/** One press of an arrow moves a border by this many percent. */
const KEY_STEP = 5;
/** After the last press of a key so long, the border has its place: a plugin hears of it once, as when it is dragged. */
const KEYS_END_MS = 400;

interface Placed {
  readonly sizes: Sizes;
  readonly border: MovableBorder;
}

/**
 * The borders in rows and columns that the user may move. Each has one owner: fdash keeps its place as long as the tab is open, or
 * the plugin hears of it at the end and says the place itself.
 */
export function useSplitters(
  { screen, places }: ScreenView,
  tabId: string,
  /** Tells the plugin the place of a border that it keeps itself. */
  tell: (id: string, value: number) => void,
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
  const settle = ({ sizes, border }: Placed) => {
    const all = movedWith(sizes, border);
    const [own, theirs] = [
      all.filter(({ value }) => value === undefined),
      all.filter(({ value }) => value !== undefined),
    ];
    setDragged({});
    if (own.length > 0) move(Object.fromEntries(own.map(({ id, ratio }) => [nameOf(id), ratio])));
    for (const one of theirs) tell(one.id, hundredths(one.ratio));
  };
  const keys = useKeysEnd(settle);
  /** Shows the sizes, which count once the user lets go. */
  const show = (sizes: Sizes, border: MovableBorder) =>
    setDragged((before) => ({ ...before, ...ratiosOf(movedWith(sizes, border)) }));
  return {
    moved: { ...Object.fromEntries([...kept, ...places]), ...dragged },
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
          keys.endOther(id);
          keys.forget();
          show(afterMove(sizes, border, Math.round((1000 * offset) / total) / 10), border);
        },
        onDragEnd: () => {
          if (dragged[id] !== undefined) settle({ sizes, border });
        },
        onKey: (key) => {
          if (key === "reset") {
            reset();
            return;
          }
          keys.endOther(id);
          const next = afterMove(sizes, border, byKey[key]);
          if (movedWith(next, border).every((one) => one.value === undefined))
            settle({ sizes: next, border });
          else {
            show(next, border);
            keys.pressed({ sizes: next, border });
          }
        },
        onReset: reset,
      };
    },
  };
}

/** Settles where a key put a border once no other press follows, or as the screen goes. */
function useKeysEnd(settle: (placed: Placed) => void) {
  const waiting = useRef<{ readonly placed: Placed; readonly timer: ReturnType<typeof setTimeout> }>(null);
  const latest = useRef(settle);
  useEffect(() => {
    latest.current = settle;
  });
  const forget = () => {
    clearTimeout(waiting.current?.timer);
    waiting.current = null;
  };
  const end = () => {
    const placed = waiting.current?.placed;
    forget();
    if (placed !== undefined) latest.current(placed);
  };
  const last = useRef(end);
  useEffect(() => () => last.current(), []);
  return {
    forget,
    /** Another border has its place now. */
    endOther: (id: string) => {
      if (waiting.current !== null && waiting.current.placed.border.id !== id) end();
    },
    pressed: (placed: Placed) => {
      forget();
      waiting.current = { placed, timer: setTimeout(end, KEYS_END_MS) };
    },
  };
}
