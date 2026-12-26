/** Ranges marked in every text of the window, by the text they are in: the document has one list for each name. */
const MARKS = new Map<string, Map<object, readonly Range[]>>();

export function mark(name: string, owner: object, ranges: readonly Range[]): void {
  if (typeof Highlight === "undefined") return;
  const all = MARKS.get(name) ?? new Map<object, readonly Range[]>();
  MARKS.set(name, all);
  if (ranges.length === 0) all.delete(owner);
  else all.set(owner, ranges);
  if (all.size === 0) CSS.highlights.delete(name);
  else CSS.highlights.set(name, new Highlight(...[...all.values()].flat()));
}
