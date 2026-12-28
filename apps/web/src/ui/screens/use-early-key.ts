import { isShortcutOf, type Keymap, type ScreenOption } from "@fdash-app/web-core";
import { type KeyboardEvent, type RefObject, useEffect, useRef } from "react";

/**
 * Keys of a screen that were pressed before it is drawn, as by who opens a file and searches in it at once. The first press of a shortcut waits
 * and is done once the screen is there. What is pressed after it is not: it may be meant for what that press opens, such as a field.
 * Answers what hears the keys on the place of the screen until then, and whether it took one.
 */
export function useEarlyKey(options: {
  readonly place: RefObject<HTMLElement | null>;
  readonly screen: Pick<ScreenOption, "id">;
  readonly keymap: Pick<Keymap, "shortcutFor">;
  /** `ended`: it will not be drawn. */
  readonly state: "opening" | "drawn" | "ended";
}): (event: KeyboardEvent) => boolean {
  const { place, screen, keymap, state } = options;
  const waiting = useRef<KeyboardEventInit | undefined>(undefined);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another screen has other keys, so what waited for the one before is dropped.
  useEffect(
    () => () => {
      waiting.current = undefined;
    },
    [screen.id],
  );
  // The effect that gives the drawn screen the focus ran before.
  useEffect(() => {
    if (state === "opening") return;
    const press = waiting.current;
    waiting.current = undefined;
    const element = place.current;
    // Who went elsewhere meanwhile is not taken back.
    if (press === undefined || state === "ended" || element === null) return;
    if (element.contains(element.ownerDocument.activeElement))
      element.dispatchEvent(new KeyboardEvent("keydown", press));
  }, [state, place]);
  return ({ nativeEvent, repeat }) => {
    if (state !== "opening" || !isShortcutOf(nativeEvent, screen.id, keymap)) return false;
    const { key, code, ctrlKey, altKey, shiftKey, metaKey } = nativeEvent;
    // A held key that opened the screen is not one of it.
    if (!repeat)
      waiting.current ??= {
        ...{ key, code, ctrlKey, altKey, shiftKey, metaKey },
        ...{ bubbles: true, cancelable: true },
      };
    return true;
  };
}
