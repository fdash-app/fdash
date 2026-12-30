const CONTROL =
  "button:not([disabled]), a[href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex='0']";

const isReachable = (element: Element) => element.closest("[inert]") === null;

/** Whether Tab leads out of the view from this element: nothing in it comes after. */
export function isLastControl(view: HTMLElement, element: Element): boolean {
  return [...view.querySelectorAll(CONTROL)].filter(isReachable).at(-1) === element;
}

/**
 * Puts the focus into a view that is shown: where it was asked for, else on its first list or text, else on its first control. Not on a
 * button that is the first only because those before it are disabled: Enter would do something else than what stands there first.
 */
export function focusFirst(view: HTMLElement): void {
  const first = (selector: string) => [...view.querySelectorAll<HTMLElement>(selector)].find(isReachable);
  const control = first(CONTROL);
  const isNextInLine = control?.matches("button") === true && first("button") !== control;
  const element =
    first("[data-autofocus]") ??
    first("[role=grid], [role=treegrid], [role=document][tabindex='0'], [data-text-edit]") ??
    (isNextInLine ? undefined : control) ??
    view;
  element.focus({ preventScroll: true });
}
