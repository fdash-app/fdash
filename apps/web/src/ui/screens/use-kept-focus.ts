import { type FocusEvent, type RefObject, useEffect, useRef } from "react";

interface Focused {
  readonly element: Element;
  /** The dialog or menu it is in, which is drawn outside of the screen. */
  readonly overlay: HTMLElement | null;
  /** The panel it is in, which Escape closes. */
  readonly panel: HTMLElement | null;
}

const isUsable = (element: Element) => element.isConnected && !element.matches(":disabled");

/** Whether an element had the focus until it could not be used any more, and nothing has it now. */
function isLost(element: Element): boolean {
  const { activeElement: now, body } = element.ownerDocument;
  return !isUsable(element) && (now === null || now === body || now === element);
}

/**
 * Keeps the focus in a screen when a drawing disables or removes what has it: the browser would give it to the page, where the keys
 * are fdash's. It goes to the panel or the dialog it was in, else to the place around the screen. Who went elsewhere stays there.
 */
export function useKeptFocus(place: RefObject<HTMLElement | null>) {
  const last = useRef<Focused | null>(null);
  // After every drawing, and after what its parts do with the focus.
  useEffect(() => {
    const had = last.current;
    if (had === null || !isLost(had.element)) return undefined;
    const keep = () => {
      if (last.current !== had || !isLost(had.element)) return;
      const around = [had.panel, had.overlay].find((one) => one?.isConnected === true) ?? place.current;
      around?.focus({ preventScroll: true });
    };
    if (had.overlay === null || had.overlay.isConnected) {
      keep();
      return undefined;
    }
    // What closed gives the focus back itself, a task later, where it can.
    const later = setTimeout(keep);
    return () => clearTimeout(later);
  });
  return {
    onFocus: ({ target }: FocusEvent) => {
      const overlay = target.closest<HTMLElement>("[role=dialog], [role=alertdialog], [role=menu]");
      last.current = { element: target, overlay, panel: target.closest<HTMLElement>("[data-closable]") };
    },
    onBlur: ({ target }: FocusEvent) => {
      if (isUsable(target)) last.current = null;
    },
  };
}
