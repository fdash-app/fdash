import { chordOf, type KeyInput } from "@fdash-app/web-core";

/**
 * The key a text is told of. Its keys go by the letter, not by the place of the key: Alt+Z is the key that says Z, on a
 * Czech or German keyboard too. With Alt a Mac types another character; the place says which letter it is then.
 */
export function textChord(event: KeyInput): string | undefined {
  const { key, code, ctrlKey, altKey, shiftKey, metaKey } = event;
  const named = /^[a-z]$/i.test(key) ? `Key${key.toUpperCase()}` : code;
  return chordOf({ key, code: named, ctrlKey, altKey, shiftKey, metaKey })?.replace("Meta", "Ctrl");
}
