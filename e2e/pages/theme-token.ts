/** An element whose computed custom properties are read (the e2e code has no DOM types). */
interface ThemedElement {
  readonly ownerDocument: {
    readonly documentElement: unknown;
    readonly defaultView: {
      getComputedStyle(element: unknown): { getPropertyValue(name: string): string };
    } | null;
  };
}

/** The value of a theme token as an element has it. Run in the page, so it uses nothing of this file. */
export function tokenOf(element: ThemedElement, name: string): string {
  const view = element.ownerDocument.defaultView;
  return view === null ? "" : view.getComputedStyle(element).getPropertyValue(name).trim();
}

/** The token on the root element of the element's document (where the plugin SDK sets it). */
export function rootTokenOf(element: ThemedElement, name: string): string {
  const view = element.ownerDocument.defaultView;
  const root = element.ownerDocument.documentElement;
  return view === null ? "" : view.getComputedStyle(root).getPropertyValue(name).trim();
}
