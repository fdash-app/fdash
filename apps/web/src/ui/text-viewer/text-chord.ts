import { chordOf, type KeyInput } from "@fdash-app/web-core";

/** The key a text is told of: the chord as everywhere in the app, with Cmd of a Mac as Ctrl. */
export function textChord(event: KeyInput): string | undefined {
  return chordOf(event)?.replace("Meta", "Ctrl");
}
