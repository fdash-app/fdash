import { type RefObject, useEffect, useMemo, useRef } from "react";

/** What the key that the user holds down was pressed for. */
export interface HeldKey {
  readonly begin: (what: string) => void;
  /** Whether it was pressed for this, and here: not in a list that was left with it. */
  readonly isFor: (what: string) => boolean;
  /** The keys of a shortcut were pressed. */
  readonly beginShortcut: (name: string) => void;
  /** Whether it was pressed for this shortcut, or without a name for any. */
  readonly isForShortcut: (name?: string) => boolean;
}

const SHORTCUT = "shortcut ";

/** `within`: an element of the document whose keys count. */
export function useHeldKey(within: RefObject<HTMLElement | null>): HeldKey {
  const begun = useRef<string | undefined>(undefined);
  useEffect(() => {
    const document = within.current?.ownerDocument;
    // Capturing: a press anywhere ends what was held, before the screen says that it was for something in it.
    const pressed = (event: KeyboardEvent) => {
      if (!event.repeat) begun.current = undefined;
    };
    document?.addEventListener("keydown", pressed, true);
    return () => document?.removeEventListener("keydown", pressed, true);
  }, [within]);
  return useMemo(
    () => ({
      begin: (what) => {
        begun.current = what;
      },
      isFor: (what) => begun.current === what,
      beginShortcut: (name) => {
        begun.current = SHORTCUT + name;
      },
      isForShortcut: (name) =>
        name === undefined ? begun.current?.startsWith(SHORTCUT) === true : begun.current === SHORTCUT + name,
    }),
    [],
  );
}
