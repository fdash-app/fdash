import { useEffect } from "react";
import type { TextDrawing } from "../../features/shared-text/text-drawing.ts";
import type { TextSession } from "../../features/shared-text/text-session.ts";

/** Some browsers never say that a scroll ended. */
const STILL_MS = 300;

/** What the browser itself does with the text (it scrolls, selects and copies) is told to the logic. */
export function useTextEvents(
  scroller: HTMLElement | null,
  session: TextSession,
  drawing: TextDrawing,
): void {
  useEffect(() => {
    if (scroller === null) return undefined;
    const ended = new AbortController();
    const { signal } = ended;
    const { ownerDocument } = scroller;
    const tellSelected = () => drawing.tellSelected();
    let fingers = 0;
    let still: ReturnType<typeof setTimeout> | undefined;
    const calm = () => {
      clearTimeout(still);
      if (fingers === 0) still = setTimeout(() => session.act((logic) => logic.touched(false)), STILL_MS);
    };
    const touched = ({ touches }: TouchEvent) => {
      fingers = touches.length;
      if (fingers > 0) session.act((logic) => logic.touched(true));
      calm();
    };
    for (const type of ["touchstart", "touchend", "touchcancel"] as const)
      scroller.addEventListener(type, touched, { passive: true, signal });
    const scrolled = () => {
      if (still !== undefined) calm();
      tellSelected();
      drawing.scrolled();
    };
    scroller.addEventListener("scroll", scrolled, { passive: true, signal });
    ownerDocument.addEventListener("selectionchange", tellSelected, { signal });
    const copied = (event: ClipboardEvent) => {
      tellSelected();
      if (session.view().selected === null) return;
      event.preventDefault();
      const text = session.act((logic) => logic.copied());
      if (text !== undefined) event.clipboardData?.setData("text/plain", text);
    };
    scroller.addEventListener("copy", copied, { signal });
    return () => {
      ended.abort();
      clearTimeout(still);
    };
  }, [scroller, session, drawing]);
}
