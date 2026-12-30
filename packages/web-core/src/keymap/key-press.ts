/**
 * What a key press does (brief 11.4), decided once for the app's one key listener:
 * - dialogs handle their own keys, but a function key the app binds still never reaches the
 *   browser there (F5 would reload the page and lose what the dialog holds);
 * - the active tab's kind may give keys another meaning (`tabKeys`: Escape closes a viewer); they
 *   win over the keymap wherever the focus is but in a dialog or a text field;
 * - a key panel (the jobs panel, m6-accessibility item 1) is a dialog whose own commands' keys
 *   work in it: Alt+J closes it and a key bound to a job command acts on the focused row;
 * - in a text field only Escape is taken, where a command has it, so `*`, `/` and every other character are typed
 *   there;
 * - in a text that is edited (`edit`, one that fills its tab) Escape, function keys and chords with Alt alone are taken
 *   too, the kind's among them, so that it can be saved, closed and left; all else is typing or the browser's: Tab,
 *   chords with Ctrl, the menu keys, and Alt too where it writes letters and moves by words (Apple);
 * - on other controls (buttons, the path bar) plain keys such as Tab, Enter and Space keep their
 *   usual meaning; chords with Ctrl, Alt or Meta, function keys and Escape still work;
 * - in a file list the command of the chord or of the character runs, in the order of `bindingsOf` (`*` inverts the
 *   selection and `/` clears it, from the main keys or the numpad); other printable characters are typed text (type to filter);
 * - on the buttons of a panel walked with the arrows (`Platform.walkButtons`) the keys of the panel switch work as in
 *   its list;
 * - Tab and Shift+Tab switch panels (Total Commander) while that command can run; where it cannot (the single
 *   layout, one panel) they keep their browser meaning and move the focus (m6-accessibility item 9).
 */
import type { KeyEventLike } from "../ports/platform.ts";
import { bindingsOf, chordOf, FOCUS_CHORDS, isTypingKey } from "./chord.ts";
import { allowedInTextInput, type Keymap } from "./keymap.ts";

export type KeyPressAction =
  | { readonly kind: "ignore" }
  /** Only keep the browser's default from happening (a bound function key in a dialog). */
  | { readonly kind: "block" }
  | { readonly kind: "command"; readonly commandId: string }
  | { readonly kind: "type"; readonly text: string };

const NO_KEYS: ReadonlyMap<string, string> = new Map();

const IGNORE: KeyPressAction = { kind: "ignore" };

/**
 * Chords that keep their browser meaning while their command cannot run (Tab and Shift+Tab move
 * the focus, Escape has nothing to close).
 */
const PASS_WHEN_DISABLED: ReadonlySet<string> = new Set([...FOCUS_CHORDS, "Escape"]);

/** The command namespaces whose keys work while focus is in a key panel (the jobs panel's). */
const PANEL_COMMAND_NAMESPACES = ["jobs.", "job."] as const;

export function keyPressAction(
  event: Omit<KeyEventLike, "preventDefault">,
  keymap: Keymap,
  isEnabled: (commandId: string) => boolean = () => true,
  kindKeys: ReadonlyMap<string, string> = NO_KEYS,
  runsOnHeldKey: (commandId: string) => boolean = () => true,
): KeyPressAction {
  const action = pressAction(event, keymap, isEnabled, kindKeys);
  // The repeat of a held key is kept from the browser too.
  if (action.kind === "command" && event.isHeld && !runsOnHeldKey(action.commandId)) return { kind: "block" };
  return action;
}

function pressAction(
  event: Omit<KeyEventLike, "preventDefault">,
  keymap: Keymap,
  isEnabled: (commandId: string) => boolean,
  kindKeys: ReadonlyMap<string, string>,
): KeyPressAction {
  if (event.defaultPrevented || event.isComposing) return IGNORE;
  const chord = chordOf(event);
  const bindings = bindingsOf(event);
  const bound = firstOf(bindings, keymap.commandFor);
  const functionKey = chord !== null && /(?:^|\+)F\d+$/.test(chord);
  if (event.focus === "dialog" || event.focus === "panel") {
    if (
      event.focus === "panel" &&
      bound !== undefined &&
      PANEL_COMMAND_NAMESPACES.some((ns) => bound.startsWith(ns))
    ) {
      return { kind: "command", commandId: bound };
    }
    return functionKey && bound !== undefined ? { kind: "block" } : IGNORE;
  }
  if (event.focus === "edit" && !leavesText(event, chord, functionKey)) return IGNORE;
  const passes = (commandId: string) =>
    chord !== null && PASS_WHEN_DISABLED.has(chord) && !isEnabled(commandId);
  // Of the bindings of the press the first counts that the tab's kind or a command has, as in `pageKeys`.
  const held = bindings.find((each) => kindKeys.has(each) || keymap.commandFor(each) !== undefined);
  const own = event.focus === "text" ? undefined : kindKeys.get(held ?? "");
  if (own !== undefined) return passes(own) ? IGNORE : { kind: "command", commandId: own };
  if (event.focus === "text" && (chord === null || !allowedInTextInput(chord))) return IGNORE;
  const inList = event.focus === "list" || event.focus === "page";
  const plain = !event.ctrlKey && !event.altKey && !event.metaKey && !functionKey && chord !== "Escape";
  const switches = event.focus === "buttons" && bound === "panel.focusOther";
  if (!inList && plain && !switches) return IGNORE;
  if (bound !== undefined) return passes(bound) ? IGNORE : { kind: "command", commandId: bound };
  return inList && isTypingKey(event) ? { kind: "type", text: event.key } : IGNORE;
}

/** Whether a press in a text that is edited is meant for the app. */
function leavesText(
  event: Pick<KeyEventLike, "ctrlKey" | "altKey" | "metaKey" | "altWrites">,
  chord: string | null,
  functionKey: boolean,
): boolean {
  if (chord === "Escape") return true;
  // The keyboard's way to the menu of the text: paste, spelling.
  if (functionKey) return chord !== "Shift+F10";
  return event.altKey && !event.ctrlKey && !event.metaKey && !event.altWrites;
}

function firstOf(
  bindings: readonly string[],
  commandOf: (binding: string) => string | undefined,
): string | undefined {
  return bindings.map(commandOf).find((commandId) => commandId !== undefined);
}
