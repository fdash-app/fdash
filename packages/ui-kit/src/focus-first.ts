const CONTROL =
  "button:not([disabled]), a[href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex='0']";

/**
 * Puts the focus into a view that is shown: where it was asked for, else on its first list or text, else on its first control. Not on a
 * button that is the first only because those before it are disabled: Enter would do something else than what stands there first.
 */
export function focusFirst(view: HTMLElement): void {
  const isReachable = (element: Element) => element.closest("[inert]") === null;
  const first = (selector: string) => [...view.querySelectorAll<HTMLElement>(selector)].find(isReachable);
  const control = first(CONTROL);
  const isNextInLine = control?.matches("button") === true && first("button") !== control;
  const element =
    first("[data-autofocus]") ??
    first("[role=grid], [role=treegrid], [role=document][tabindex='0']") ??
    (isNextInLine ? undefined : control) ??
    view;
  element.focus({ preventScroll: true });
}
