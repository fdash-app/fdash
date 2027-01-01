import { useEffect } from "react";

/**
 * Where the keyboard goes back to when a menu closes (owner decision 2027-01-01): to what had the
 * focus before the menu was opened. A press of the mouse or a finger moves the focus to what is
 * pressed (a tab, a button) before the menu opens, so "before" is read as the press starts. A menu
 * opened by a key has its opener focused, which is then the place to return to.
 */

/** What had the focus as the last press started; `null` once a key was used. */
let beforePress: Element | null = null;

/** Keeps the focus of before a press, for menus (`UiRoot` calls it once). */
export function usePressOrigin(document: Document | undefined): void {
  useEffect(() => {
    if (document === undefined) return;
    const onPress = () => {
      beforePress = document.activeElement;
    };
    const onKey = () => {
      beforePress = null;
    };
    document.addEventListener("pointerdown", onPress, true);
    document.addEventListener("keydown", onKey, true);
    return () => {
      document.removeEventListener("pointerdown", onPress, true);
      document.removeEventListener("keydown", onKey, true);
      beforePress = null;
    };
  }, [document]);
}

/** What had the focus before the press that opens a menu now; `null` when no press did. */
export function focusBeforePress(): Element | null {
  return beforePress?.isConnected === true ? beforePress : null;
}

/** The marks of a file list, and of the one the keyboard goes to (the active panel's). */
export const FILE_LIST_MARK = "data-file-list";
export const FOCUS_HOME_MARK = "data-focus-home";

/**
 * Where a closed menu really puts the focus: `earlier`, but the active panel's list when `earlier`
 * was a file list (a press on the other panel's tab makes that one active) or can no longer be used.
 */
export function menuReturnTarget(earlier: Element | null, document: Document): Element | null {
  const isUsable = earlier?.isConnected === true && earlier !== document.body;
  if (isUsable && !earlier.hasAttribute(FILE_LIST_MARK)) return earlier;
  const homes = [...document.querySelectorAll(`[${FOCUS_HOME_MARK}]`)];
  return homes.find((home) => home.closest("[inert]") === null) ?? earlier;
}
