import {
  EARLY_KEY_MS,
  isDangerous,
  isEarly,
  type Keymap,
  type ScreenOption,
  type ScreenView,
  waitingAfter,
} from "@fdash-app/web-core";
import { type KeyboardEvent, type RefObject, useCallback, useEffect, useRef } from "react";

/**
 * Keys of a screen that were pressed before it is drawn, as by who opens a file and searches in it at once. The last press of a shortcut waits
 * and is done once the screen is there, unless the user did something else since (`waitingAfter`, a press with the pointer), looked elsewhere
 * or waited too long, or it does something dangerous.
 * Answers what hears the keys on the place of the screen until then, and whether it took one.
 */
export function useEarlyKey(options: {
  readonly place: RefObject<HTMLElement | null>;
  readonly screen: Pick<ScreenOption, "id">;
  readonly keymap: Pick<Keymap, "shortcutFor">;
  /** Chords that are fdash's until the screen is there. */
  readonly kept: ReadonlySet<string>;
  readonly drawing: ScreenView["screen"] | undefined;
  /** `ended`: it will not be drawn. */
  readonly state: "opening" | "drawn" | "ended";
}): (event: KeyboardEvent) => boolean {
  const { place, screen, keymap, kept, drawing, state } = options;
  const keys = { screenId: screen.id, keymap };
  const waiting = useRef<Press>(undefined);
  const tooLate = useRef<ReturnType<typeof setTimeout>>(undefined);
  const wait = useCallback((press: Press | undefined) => {
    if (press === waiting.current) return;
    clearTimeout(tooLate.current);
    waiting.current = press;
    if (press !== undefined)
      tooLate.current = setTimeout(() => {
        waiting.current = undefined;
      }, EARLY_KEY_MS);
  }, []);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another screen has other keys, so what waited for the one before is dropped.
  useEffect(() => () => wait(undefined), [screen.id, wait]);
  useEffect(() => {
    const page = place.current?.ownerDocument;
    if (state !== "opening" || page === undefined) return undefined;
    const forget = () => wait(undefined);
    const looked = () => {
      if (page.visibilityState === "hidden") forget();
    };
    page.addEventListener("pointerdown", forget, true);
    page.addEventListener("visibilitychange", looked);
    return () => {
      page.removeEventListener("pointerdown", forget, true);
      page.removeEventListener("visibilitychange", looked);
    };
  }, [state, place, wait]);
  // The effect that gives the drawn screen the focus ran before.
  // biome-ignore lint/correctness/useExhaustiveDependencies: only the first drawing counts.
  useEffect(() => {
    if (state === "opening") return;
    const press = waiting.current;
    wait(undefined);
    const element = place.current;
    // Who went elsewhere meanwhile is not taken back.
    if (press === undefined || state === "ended" || element === null) return;
    if (drawing === undefined || isDangerous(press, drawing, keys)) return;
    if (element.contains(element.ownerDocument.activeElement))
      element.dispatchEvent(new KeyboardEvent("keydown", { ...press, bubbles: true, cancelable: true }));
  }, [state, place]);
  return ({ nativeEvent, repeat }) => {
    if (state !== "opening") return false;
    const { key, code, ctrlKey, altKey, shiftKey, metaKey } = nativeEvent;
    const press = { key, code, ctrlKey, altKey, shiftKey, metaKey };
    const isTaken = isEarly(press, kept, keys);
    // A held key that opened the screen is not one of it.
    if (!repeat) wait(waitingAfter(waiting.current, press, isTaken));
    return isTaken;
  };
}

type Press = Parameters<typeof isEarly>[0];
