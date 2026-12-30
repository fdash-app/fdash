/** A class with Tailwind's variant `selection:`, or an own variant that ends in `::selection`. */
const SELECTION_CLASS = /(?:[\w-]+:)*(?:selection|\[[^\]\s]*::selection\]):[\w-]+-[\w-]+/g;

/**
 * Classes in a source file that colour selected text. The colours are the page's (`html::selection` in the theme): with a
 * rule for an element around a text area, Chromium takes seconds to style one with a long text again.
 */
export function selectionRuleViolations(fileName: string, source: string): string[] {
  return [...source.matchAll(SELECTION_CLASS)].map(([found]) => `${fileName}: ${found}`);
}
