import { type FocusEvent, type RefObject, useLayoutEffect, useRef } from "react";
import { focusIsFree } from "./focus-return.ts";

/** Marks an item of a bar with its id, and the button of the bar's menu. */
export const BAR_ITEM = "data-bar-item-id";
export const BAR_MENU = "data-bar-menu";

/**
 * Gives the focus to the menu button of a bar when the item that has it goes into the menu, and keeps it there: the button stands in
 * another place, so it is another one, when more items follow.
 */
export function useBarFocus(bar: RefObject<HTMLElement | null>) {
  const had = useRef<string | null>(null);
  // After every drawing: only then the item is gone.
  useLayoutEffect(() => {
    const box = bar.current;
    if (had.current === null || box === null || !focusIsFree(box)) return;
    const items = [...box.querySelectorAll(`[${BAR_ITEM}]`)];
    if (items.some((item) => item.getAttribute(BAR_ITEM) === had.current)) return;
    box.querySelector<HTMLElement>(`[${BAR_MENU}]`)?.focus({ preventScroll: true });
  });
  return {
    onFocus: ({ target }: FocusEvent) => {
      // The menu button is in no item.
      had.current = target.closest(`[${BAR_ITEM}]`)?.getAttribute(BAR_ITEM) ?? "";
    },
    onBlur: ({ target }: FocusEvent) => {
      // One that is taken out of the page loses the focus too.
      if (target.isConnected) had.current = null;
    },
  };
}
