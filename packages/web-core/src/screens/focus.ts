import { arranged } from "./arrangement.ts";
import { childrenOf, labelOf, type ScreenDescription } from "./description.ts";
import type { ScreenView } from "./screen-view.ts";

const TAKE_FOCUS: ReadonlySet<string> = new Set(["textField", "checkbox", "select"]);

interface FieldToFocus {
  readonly id: string;
  /** The sections around it, which may be folded. */
  readonly sections: readonly string[];
}

/** The field that a plugin wants the focus in. It is given once, by who draws that field; what the user does before that ends it. */
export class AskedFocus {
  #field: string | undefined;

  /**
   * Finds the field with a label that can be used: in the open dialog, else the first one of the screen. Answers the folded sections
   * with those around it opened, or `undefined` when there is none.
   */
  ask(
    { screen, folded }: Pick<ScreenView, "screen" | "folded">,
    label: string,
  ): ScreenView["folded"] | undefined {
    const found = fieldIn(screen, [arranged(screen).dialog ?? "root"], label, []);
    this.#field = found?.id ?? this.#field;
    return found && new Map([...folded, ...found.sections.map((id) => [id, false] as const)]);
  }

  /** The field that still gets it. */
  get field(): string | undefined {
    return this.#field;
  }

  /** Whether a field gets it now. */
  take(id: string): boolean {
    const isAsked = this.#field === id;
    if (isAsked) this.forget();
    return isAsked;
  }

  forget(): void {
    this.#field = undefined;
  }
}

function fieldIn(
  screen: ScreenDescription,
  ids: readonly string[],
  label: string,
  sections: readonly string[],
): FieldToFocus | undefined {
  for (const id of ids) {
    const element = screen.elements.get(id);
    if (element === undefined) continue;
    const isOff = "disabled" in element && element.disabled === true;
    if (TAKE_FOCUS.has(element.type) && labelOf(element) === label && !isOff) return { id, sections };
    const around = element.type === "section" ? [...sections, id] : sections;
    const inside = fieldIn(screen, childrenOf(element), label, around);
    if (inside !== undefined) return inside;
  }
  return undefined;
}
