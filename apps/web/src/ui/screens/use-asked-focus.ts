import type { ScreenSession, ScreenView } from "@fdash-app/web-core";
import { type KeyboardEvent, type MouseEvent, type RefObject, useEffect } from "react";
import { useDrawing } from "./drawing.ts";

/** Gives the focus to a field when its plugin asks for that or the user presses its shortcut, once, and selects the text in it. */
export function useAskedFocus(id: string, control: RefObject<Pick<HTMLElement, "focus"> | null>): void {
  const { typing } = useDrawing();
  // After every drawing: a wish draws the screen again.
  useEffect(() => {
    const field = control.current;
    if (field === null || typing()?.askedFocus.take(id) !== true) return;
    field.focus();
    if (field instanceof HTMLInputElement || field instanceof HTMLTextAreaElement) field.select();
  });
}

const isTextField = (target: EventTarget) =>
  target instanceof Element && target.matches("input:not([type=checkbox], [type=radio]), textarea");

/**
 * For the drawing around the fields: tells the session when the user goes into a text field by themselves, where the plugin does not
 * take them away from, and ends a wish for a field that this drawing does not have.
 */
export function useFocusOfUser(
  typing: () => Pick<ScreenSession, "view" | "askedFocus"> | undefined,
  view: ScreenView,
) {
  // After the effects of the fields. A newer view brings its own drawing.
  useEffect(() => {
    const now = typing();
    if (now?.view === view) now.askedFocus.forget();
  }, [typing, view]);
  const entered = (target: EventTarget) => {
    if (isTextField(target)) typing()?.askedFocus.entered();
  };
  return {
    onClick: ({ target }: MouseEvent) => entered(target),
    onKeyUp: ({ key, target }: KeyboardEvent) => {
      if (key === "Tab") entered(target);
    },
  };
}
