import { Component, createRef, type ReactNode } from "react";

/** Marks the element of a screen that a control belongs to, so that it is found when it is drawn in another place. */
export const PART = "data-screen-part";

/** The controls of one element of a screen; it adds no box. */
export function PartMark({ id, children }: { readonly id: string; readonly children: ReactNode }) {
  return (
    <div className="contents" {...{ [PART]: id }}>
      {children}
    </div>
  );
}

interface Focus {
  readonly part: string;
  /** Which of the controls in it. */
  readonly nth: number;
  readonly selection: readonly [number, number] | undefined;
}

const CONTROLS = "button, input, textarea, select, a[href], [tabindex]";
const isText = (element: Element) =>
  element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement;

const controlsOf = (part: Element) => [...part.querySelectorAll<HTMLElement>(CONTROLS)];

/**
 * Keeps the focus and the caret on the same element when fdash takes the other arrangement of a screen, because a control that stands
 * in another place is another one for the browser. (A class, because only this can look at what is there before it goes.)
 */
export class FocusKeeper extends Component<{ readonly arrangement: string; readonly children: ReactNode }> {
  readonly #screen = createRef<HTMLDivElement>();

  override getSnapshotBeforeUpdate({ arrangement }: { readonly arrangement: string }): Focus | null {
    const active = this.#screen.current?.ownerDocument.activeElement ?? null;
    const part = active?.closest(`[${PART}]`);
    const id = part?.getAttribute(PART);
    if (
      arrangement === this.props.arrangement ||
      !(active instanceof HTMLElement) ||
      !part ||
      !id ||
      !this.#screen.current?.contains(part)
    )
      return null;
    const { selectionStart: start, selectionEnd: end } = isText(active)
      ? active
      : { selectionStart: null, selectionEnd: null };
    return {
      part: id,
      nth: controlsOf(part).indexOf(active),
      selection: start === null || end === null ? undefined : [start, end],
    };
  }

  override componentDidUpdate(_props: unknown, _state: unknown, focus: Focus | null): void {
    const page = this.#screen.current?.ownerDocument;
    if (focus === null || page?.activeElement !== page?.body) return;
    const parts = [...(this.#screen.current?.querySelectorAll(`[${PART}]`) ?? [])];
    const part = parts.find((one) => one.getAttribute(PART) === focus.part);
    const control = part === undefined ? undefined : controlsOf(part)[focus.nth];
    control?.focus({ preventScroll: true });
    if (control !== undefined && isText(control) && focus.selection !== undefined)
      control.setSelectionRange(...focus.selection);
  }

  override render(): ReactNode {
    return (
      <div ref={this.#screen} className="contents">
        {this.props.children}
      </div>
    );
  }
}
