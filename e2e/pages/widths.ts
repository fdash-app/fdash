import { expect, type Locator, type Page } from "@playwright/test";

/** An element as {@link tooWide} sees it (the e2e code has no DOM types). */
interface Box {
  readonly children: Iterable<Box>;
  readonly tagName: string;
  readonly textContent: string | null;
  readonly scrollWidth: number;
  readonly clientWidth: number;
  readonly ownerDocument: {
    readonly defaultView: { getComputedStyle(element: Box): { readonly overflowX: string } } | null;
  };
  getBoundingClientRect(): { readonly left: number; readonly right: number };
}

/**
 * Runs in the page: what reaches past the sides of `root`, and what would scroll sideways in it. What an element cuts
 * off on purpose (a name with an ellipsis) is not looked at; the element itself is.
 */
function tooWide(root: Box): readonly string[] {
  const { left, right } = root.getBoundingClientRect();
  const found: string[] = [];
  const look = (element: Box) => {
    const text = `${element.tagName.toLowerCase()} "${(element.textContent ?? "").slice(0, 60)}"`;
    const box = element.getBoundingClientRect();
    // A text for screen readers alone is drawn as one pixel.
    if (box.right - box.left <= 1) return;
    if (box.left < left - 0.5 || box.right > right + 0.5) found.push(`${text} reaches outside`);
    const overflow = element.ownerDocument.defaultView?.getComputedStyle(element).overflowX;
    const scrolls = overflow === "auto" || overflow === "scroll";
    if (scrolls && element.scrollWidth > element.clientWidth) {
      found.push(`${text} scrolls: ${element.scrollWidth} px in ${element.clientWidth} px`);
    }
    if (overflow === "visible" || scrolls) for (const child of element.children) look(child);
  };
  for (const child of root.children) look(child);
  return found;
}

/** Nothing in `root` is wider than it, and nothing in it scrolls sideways. */
export async function expectNothingWider(root: Locator, where: string): Promise<void> {
  await expect(root).toBeVisible();
  expect(await root.evaluate(tooWide), where).toEqual([]);
}

/** A drop-down list as {@link cutChoices} sees it. */
interface List {
  readonly labels: ArrayLike<{ readonly textContent: string | null }>;
  readonly offsetWidth: number;
  readonly style: { cssText: string };
  cloneNode(deep: true): List;
  after(copy: List): void;
  remove(): void;
}

/** Runs in the page: the lists narrower than a copy that takes the width its widest choice needs. */
function cutChoices(lists: readonly List[]): readonly string[] {
  return lists.flatMap((list) => {
    const copy = list.cloneNode(true);
    copy.style.cssText = "position: absolute; width: max-content; max-width: none; min-width: 0";
    list.after(copy);
    const needed = copy.offsetWidth;
    copy.remove();
    return needed > list.offsetWidth
      ? [`${list.labels[0]?.textContent} needs ${needed} px and has ${list.offsetWidth}`]
      : [];
  });
}

/** No drop-down list in `root` cuts one of its choices. */
export async function expectChoicesWhole(root: Locator, where: string): Promise<void> {
  const lists = root.getByRole("combobox");
  expect(await lists.evaluateAll(cutChoices), where).toEqual([]);
}

/** Text in `percent` of its size, as a user sets it in the browser; everything measured in `rem` grows with it. */
export async function enlargeText(page: Page, percent: number): Promise<void> {
  await page.evaluate(`{
    const { style } = document.documentElement;
    style.fontSize = "";
    style.fontSize = parseFloat(getComputedStyle(document.documentElement).fontSize) * ${percent / 100} + "px";
  }`);
}
