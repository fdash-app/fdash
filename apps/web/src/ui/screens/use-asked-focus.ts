import { type RefObject, useEffect } from "react";
import { useDrawing } from "./drawing.ts";

/** Gives the focus to a field when its plugin asks for that, once, and selects the text in it. */
export function useAskedFocus(id: string, control: RefObject<HTMLElement | null>): void {
  const { session } = useDrawing();
  // After every drawing: a wish draws the screen again.
  useEffect(() => {
    const field = control.current;
    if (field === null || session()?.askedFocus.take(id) !== true) return;
    field.focus();
    if (field instanceof HTMLInputElement || field instanceof HTMLTextAreaElement) field.select();
  });
}
