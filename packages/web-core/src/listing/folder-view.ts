import { type Row, type ViewOptions, viewEntries } from "./listing-view.ts";

interface Kept {
  readonly options: ViewOptions;
  readonly view: readonly Row[];
}

/** Two panels may show one folder in two orders; a third order is sorted again. */
const KEPT_ORDERS = 2;
const kept = new WeakMap<readonly Row[], readonly Kept[]>();

/**
 * {@link viewEntries}, sorted once for all who show the same listing the same way: a panel, and a viewer that steps
 * through its files. The same listing and options give the same array.
 */
export function folderView(entries: readonly Row[], options: ViewOptions): readonly Row[] {
  const known = kept.get(entries) ?? [];
  const same = known.find((each) => isSame(each.options, options));
  if (same !== undefined) return same.view;
  const view = viewEntries(entries, options);
  kept.set(entries, [{ options, view }, ...known].slice(0, KEPT_ORDERS));
  return view;
}

function isSame(a: ViewOptions, b: ViewOptions): boolean {
  return (
    a.sort.key === b.sort.key &&
    a.sort.dir === b.sort.dir &&
    a.showHidden === b.showHidden &&
    a.collator === b.collator
  );
}
