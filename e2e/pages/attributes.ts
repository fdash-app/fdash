import type { Locator } from "@playwright/test";

/**
 * An attribute of every element a locator finds now, in order, read in one go. Asking one element after the other waits for
 * ever for one that went away meanwhile, so what repeats the question never asks again.
 */
export function attributesOf(elements: Locator, name: string): Promise<(string | null)[]> {
  return elements.evaluateAll(
    (found: { getAttribute(name: string): string | null }[], asked) =>
      found.map((element) => element.getAttribute(asked)),
    name,
  );
}
