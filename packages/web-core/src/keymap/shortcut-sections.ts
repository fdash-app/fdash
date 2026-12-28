/**
 * What the keyboard shortcuts page lists (owner decision 2026-12-20): the registry's commands in
 * their groups, filtered by a search over the title and the chords, each with its edited chords,
 * whether it differs from the defaults and the other commands sharing one of its chords.
 */
import { canonicalChord, typesCharacter } from "./chord.ts";
import { buildKeymap } from "./keymap.ts";
import { isReservedChord } from "./reserved-chords.ts";
import { editedChords, isChanged, type ShortcutEditor } from "./shortcut-editor.ts";
import { SHORTCUT_GROUPS, type ShortcutGroup, shortcutGroup } from "./shortcut-groups.ts";

/** A command as the page shows it: its id, translated title and the group it declares, if any. */
export interface ShortcutCommand {
  readonly id: string;
  readonly title: string;
  readonly group?: ShortcutGroup;
  /** The keys that a plugin asks for its command. */
  readonly recommended?: readonly string[];
  /** A plugin's shortcut: the screen it holds in, which has a section of its own. */
  readonly screen?: { readonly id: string; readonly title: string };
}

export interface ShortcutRow {
  readonly commandId: string;
  readonly title: string;
  readonly chords: readonly string[];
  /** The chords differ from the defaults ("Reset" is offered). */
  readonly changed: boolean;
  /** Waiting for a key press. */
  readonly recording: boolean;
  /** Chords of this command that other commands have too (a plugin's, a stored keymap's). */
  readonly conflicts: readonly SharedChord[];
  /** Chords of a plugin's shortcut that commands of fdash have, which do not hear them in its screen. */
  readonly covers: readonly SharedChord[];
  /** The keys that its plugin asks for and it did not get, as long as the user gave it none of their own. */
  readonly notGiven: readonly NotGivenChord[];
}

export interface NotGivenChord {
  readonly chord: string;
  /** The command that has it, or that the browser keeps it, or that it types a character. */
  readonly why: { readonly usedBy: string } | "reserved" | "types";
}

export interface SharedChord {
  readonly chord: string;
  readonly others: readonly string[];
}

export interface ShortcutSection {
  /** The group, or the id of the screen of a plugin. */
  readonly id: string;
  readonly title: { readonly group: ShortcutGroup } | { readonly screen: string };
  readonly rows: readonly ShortcutRow[];
}

/**
 * The page's sections in group order, then those of the plugins' screens, rows sorted by title with `compare`; empty sections
 * are left out. `query` matches a title or a chord as a part (case ignored), or a whole chord written in any
 * modifier order (`shift+ctrl+c`).
 */
export function shortcutSections(
  editor: ShortcutEditor,
  commands: readonly ShortcutCommand[],
  query: string,
  compare: (a: string, b: string) => number,
): readonly ShortcutSection[] {
  const { conflicts, bound } = buildKeymap(editor.bindings);
  const matches = matcher(query);
  const declared = new Map(commands.map((command) => [command.id, command]));
  const screens = new Map(
    commands.flatMap(({ screen }) => (screen === undefined ? [] : [[screen.id, screen]])),
  );
  const rows = commands
    .map((command): ShortcutRow => {
      const chords = editedChords(editor, command.id);
      const { recommended = [] } = command;
      return {
        commandId: command.id,
        title: command.title,
        chords,
        changed: isChanged(editor, command.id),
        recording: editor.recording === command.id,
        conflicts: conflicts
          .filter((conflict) => conflict.commandIds.includes(command.id))
          .map(({ chord, commandIds }) => ({ chord, others: commandIds.filter((id) => id !== command.id) })),
        covers:
          command.screen === undefined
            ? []
            : chords.flatMap((chord) => {
                const covered = bound.get(chord);
                return covered === undefined ? [] : [{ chord, others: [covered] }];
              }),
        notGiven: chords.every((chord) => recommended.includes(chord))
          ? recommended
              .filter((chord) => !chords.includes(chord))
              .flatMap((chord) => notGiven(chord, bound.get(chord)) ?? [])
          : [],
      };
    })
    .filter(matches)
    .sort((a, b) => compare(a.title, b.title));
  const of = (row: ShortcutRow) => declared.get(row.commandId);
  return [
    ...SHORTCUT_GROUPS.map((group) => ({
      id: group,
      title: { group },
      rows: rows.filter(
        (row) => of(row)?.screen === undefined && shortcutGroup(row.commandId, of(row)?.group) === group,
      ),
    })),
    ...[...screens.values()].map(({ id, title }) => ({
      id,
      title: { screen: title },
      rows: rows.filter((row) => of(row)?.screen?.id === id),
    })),
  ].filter((section) => section.rows.length > 0);
}

/** Why a command has not got a key; `undefined` when the key is free, so the user took it away or can give it. */
function notGiven(chord: string, usedBy: string | undefined): NotGivenChord | undefined {
  if (typesCharacter(chord)) return { chord, why: "types" };
  if (usedBy !== undefined) return { chord, why: { usedBy } };
  return isReservedChord(chord) ? { chord, why: "reserved" } : undefined;
}

function matcher(query: string): (row: ShortcutRow) => boolean {
  const text = query.trim().toLowerCase();
  if (text === "") return () => true;
  const chord = canonicalChord(query.trim());
  return (row) =>
    row.title.toLowerCase().includes(text) ||
    row.chords.some((bound) => bound === chord || bound.toLowerCase().includes(text));
}
