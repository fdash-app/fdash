/** What the keys of a text that is edited do besides typing, wherever the keyboard has its letters. */
import type { KeyboardEvent } from "react";

export type TextEditKey = "tab" | "undo" | "redo";

export function textEditKey(event: KeyboardEvent): TextEditKey | undefined {
  const { ctrlKey, altKey, metaKey, shiftKey, nativeEvent } = event;
  if (nativeEvent.isComposing || altKey) return undefined;
  if (event.key === "Tab") return ctrlKey || metaKey || shiftKey ? undefined : "tab";
  if (ctrlKey === metaKey) return undefined;
  const letter = letterOf(event);
  if (letter === "z") return shiftKey ? "redo" : "undo";
  return letter === "y" && ctrlKey && !shiftKey ? "redo" : undefined;
}

/** The letter of the key, or where it would be on a Latin keyboard when it writes another script. */
function letterOf({ key, code }: KeyboardEvent): string {
  return /^[\x20-\x7e]$/.test(key) ? key.toLowerCase() : code.replace(/^Key/, "").toLowerCase();
}
