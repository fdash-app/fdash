import { z } from "zod";

/**
 * Shortcuts that plugins name (ADR-0060): the manifest gives each a name, a title and the keys it begins with, the user changes the
 * keys in fdash, and the plugin only ever hears the name.
 */

/** What a plugin calls a shortcut, in its manifest, its screens and its pages. */
export const SHORTCUT_NAME_PATTERN = /^[A-Za-z][A-Za-z0-9]{0,63}$/;

/** Names with keys of the system, which every screen and page may use without its manifest. */
export const OWN_SHORTCUTS = ["undo", "redo", "done"] as const;

/**
 * Keys that no plugin gets, whatever its manifest or the user says: those one leaves, walks and presses with, without which
 * somebody at a keyboard would not get out of a screen.
 */
export const KEPT_CHORDS: readonly string[] = [
  "Escape",
  "Tab",
  "Shift+Tab",
  "Enter",
  "NumpadEnter",
  "Space",
  "ContextMenu",
  "Shift+F10",
  "Alt+F10",
];

const anyOf = (texts: readonly string[]) => texts.map((text) => text.replace("+", "\\+")).join("|");

/**
 * A key chord in canonical form (`KeyChordSchema`) that is none of {@link KEPT_CHORDS}, or a sign alone (`*`, `+`), which is
 * whatever key types it (`isCharacterChord`).
 */
const ShortcutKeySchema = z
  .string()
  .regex(
    new RegExp(
      `^(?!(?:${anyOf(KEPT_CHORDS)})$)(?:(?:Ctrl\\+)?(?:Alt\\+)?(?:Shift\\+)?(?:Meta\\+)?[^+\\s]+|\\+)$`,
    ),
    "Expected a key chord such as 'Ctrl+F' that fdash does not keep for itself",
  );

/** A shortcut of a viewer, a page or a screen. fdash lists it in its settings under the name of the plugin. */
export const ShortcutContributionSchema = z.strictObject({
  /** Named by the plugin's code; unique in its viewer, page or screen. */
  id: z
    .string()
    .regex(
      new RegExp(`^(?!(?:${anyOf(OWN_SHORTCUTS)})$)[A-Za-z][A-Za-z0-9]{0,63}$`),
      "Expected letters and digits, and none of fdash's own names (undo, redo, done)",
    ),
  title: z.string().min(1).max(200),
  /** What it begins with; none by default, so that the user gives it one. */
  keys: z.array(ShortcutKeySchema).default([]),
});

/** Of one viewer, page or screen. */
export const ShortcutListSchema = z.array(ShortcutContributionSchema).max(100);

/** The keys that the shortcuts of a page have now, by their names. */
export const ShortcutKeysSchema = z.record(
  z.string().regex(SHORTCUT_NAME_PATTERN),
  z.array(z.string().min(1)),
);

export type ShortcutKeys = z.infer<typeof ShortcutKeysSchema>;
