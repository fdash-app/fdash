import { KeyChordSchema } from "@fdash-app/contracts";
import { tabKeys } from "../tab-kinds/tab-questions.ts";
import type { TabState } from "../workspace/workspace-state.ts";
import { FOCUS_CHORDS } from "./chord.ts";
import type { Keymap } from "./keymap.ts";

/** What fdash still does while a page has the focus: tabs, the other panel, the panel's buttons, the jobs, the viewer. */
const COMMANDS = /^(?:tab\.|viewer\.|panel\.focus(?:Other|Buttons)$|jobs\.toggle$)/;

/** Bound to any command, as Copy is, it is fdash's: left to the browser it would load the whole app again. */
const RELOAD_KEY = "F5";

/** A key a page has no use for as text or to move the focus: with a modifier, or a function key. */
const TAKEN_FROM_PAGES = /(?:^|\+)(?:Ctrl|Alt|Meta)\+|^(?:Shift\+)?F\d+$/;

/**
 * The keys a tab's page hands back to fdash (`init.appKeys`), chord to command id: those of the tab's
 * kind, those of {@link COMMANDS} and {@link RELOAD_KEY}. All others are the page's; a file command has nothing to act
 * on there anyway. Tab stays the page's also where a kind wants it while the command cannot run (`canRun`).
 */
export function pageKeys(
  tab: TabState,
  keymap: Pick<Keymap, "bound" | "liveChordsOf">,
  canRun: (commandId: string) => boolean = () => true,
): ReadonlyMap<string, string> {
  const keys = new Map<string, string>();
  for (const [chord, commandId] of keymap.bound) {
    const taken = COMMANDS.test(commandId) && TAKEN_FROM_PAGES.test(chord);
    if (!taken && chord !== RELOAD_KEY) continue;
    keys.set(chord, commandId);
  }
  for (const [chord, commandId] of tabKeys(tab, keymap.liveChordsOf)) {
    // Without an editor, or one for this file, Edit's key is the page's, as any other.
    const needsToRun = FOCUS_CHORDS.has(chord) || commandId === "entry.edit";
    if (!needsToRun || canRun(commandId)) keys.set(chord, commandId);
  }
  // A page names the keypad's Enter as such, and it is Enter where nothing has it itself (`bindingsOf`).
  const taken = new Set([...keymap.bound].map(([chord]) => chord));
  for (const [chord, commandId] of [...keys]) {
    const onKeypad = chord.replace(/(^|\+)Enter$/, "$1NumpadEnter");
    if (!taken.has(onKeypad) && !keys.has(onKeypad)) keys.set(onKeypad, commandId);
  }
  // A page refuses the whole message for a sign such as `+`.
  return new Map([...keys].filter(([chord]) => KeyChordSchema.safeParse(chord).success));
}
