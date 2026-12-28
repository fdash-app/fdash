import type { ScreenElementOf, ScreenKeyAct, ScreenPicture } from "@fdash-app/contracts";
import type { PictureSource } from "@fdash-app/ui-kit";
import type {
  MovedBorders,
  ScreenFront,
  ScreenSession,
  ScreenView,
  Sizes,
  UserAction,
} from "@fdash-app/web-core";
import { createContext, type KeyboardEvent, type ReactNode, useContext } from "react";
import type { ShownTexts } from "./shown-texts.ts";
import type { SnippetFields } from "./snippet-fields.ts";
import type { HeldKey } from "./use-held-key.ts";
import type { SplitterOf } from "./use-splitters.ts";

/** A button that was pressed, before the user confirmed it. */
export interface Press {
  readonly id: string;
  readonly row?: string;
  readonly action?: string;
  readonly button: {
    readonly label: string;
    readonly name?: string | undefined;
    readonly style?: "primary" | "danger" | undefined;
    readonly confirm?: string | undefined;
    readonly act?: ScreenKeyAct | undefined;
    readonly repeats?: true | undefined;
  };
  /** The key was held down, and the keyboard says it again. */
  readonly held?: boolean;
}

/** Whether a press rests while the plugin is away: fdash itself does an act in a text. */
export const needsPlugin = ({ act, confirm }: Pick<Press["button"], "act" | "confirm">) =>
  act === undefined || confirm !== undefined;

/** What the drawn parts of one screen share. */
export interface Drawing {
  readonly tabId: string;
  /** The screen whatever tab it is in, and its plugin. */
  readonly screenKey: string;
  readonly pluginId: string;
  /** The name of the plugin. */
  readonly plugin: string;
  /** Its `screen` is the one that stands in the room of the tab (web-core `standing`). */
  readonly view: ScreenView;
  /** The rows whose parts stand beside each other. */
  readonly rows: ReadonlyMap<string, Sizes>;
  /** Where the user put the borders. */
  readonly moved: MovedBorders;
  readonly splitterOf: SplitterOf;
  /** The unit in rem. */
  readonly unit: number;
  /** The session as it is now; `undefined` while the plugin hears nothing. */
  readonly session: () => ScreenSession | undefined;
  /** Where fields take what is typed and fdash keeps what it does itself, also while the plugin is away. */
  readonly typing: () =>
    | Pick<ScreenSession, "view" | "askedFocus" | "change" | "edit" | "fold" | "tell" | "forget" | "cursorTo">
    | undefined;
  /**
   * The one way for what only the plugin can do: nothing happens while it is away. Whatever leads here rests then (`isAway`), with
   * `aria-disabled` and as always to the eye.
   */
  readonly act: (action: UserAction) => void;
  /** The user closes a dialog, a panel or details, which fdash does at once. */
  readonly dismiss: (id: string) => void;
  /** What keys act on, with the main button and the cards that digits choose from. */
  /** Escape closes the panel in front first, else this. */
  readonly closeByEscape: (id: string) => void;
  readonly front: ScreenFront;
  /** It is the active tab: the environment's Back is for what stands in it. */
  readonly isActive: boolean;
  /** The plugin hears nothing now: what is shown stays as it is, and only what needs the plugin rests. */
  readonly isAway: boolean;
  /** What fdash says of that. It stands beside the drawing, and in a dialog, which covers that place. */
  readonly words: ReactNode;
  /** The width of the tab in rem. */
  readonly width: number;
  /** Asks first where the button wants it. */
  readonly press: (press: Press) => void;
  /** Enter in a field that `submits`, or does something with a text. `held`: the keyboard says it again. */
  readonly submit: (field: ScreenElementOf<"textField">, held: boolean) => void;
  readonly heldKey: HeldKey;
  /** Does what a shortcut of the screen does with this Enter in a field; `false`: it has none, so the Enter is the field's. */
  readonly enterOfShortcut: (event: KeyboardEvent, field: ScreenElementOf<"textField">) => boolean;
  /** The keys of a shortcut by its name, to show at its element. */
  readonly keysOf: (shortcut: string | undefined) => readonly string[];
  readonly picture: (picture: ScreenPicture) => PictureSource;
  readonly snippets: SnippetFields;
  readonly texts: ShownTexts;
}

const DrawingContext = createContext<Drawing | null>(null);

export const DrawingProvider = DrawingContext.Provider;

export function useDrawing(): Drawing {
  const drawing = useContext(DrawingContext);
  if (drawing === null) throw new Error("useDrawing must be used inside DrawingProvider");
  return drawing;
}

/** Props of a drawn element of one type. */
export interface Drawn<E> {
  readonly element: E;
}
