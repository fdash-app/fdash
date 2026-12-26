/**
 * The images of a folder for Next and Previous on an fdash that does not tell them (before plugin API 0.6.2;
 * `image-steps.ts`): the page lists the folder itself, and this picks the files the viewer shows, in name order (numbers
 * by value, so `img2` comes before `img10`), keeping the shown file even when it is hidden.
 */

/** File name endings the viewer shows (the manifest's `extensions`). */
const IMAGE_EXTENSIONS = [".jpg", ".jpeg", ".png", ".gif", ".webp", ".avif", ".bmp", ".svg", ".ico"];

/** What the viewer needs of a listed entry; the listing's entries have these fields. */
export interface ListedEntry<P> {
  readonly path: P;
  readonly displayName: string;
  readonly kind: string;
  readonly isHidden: boolean;
  /** Bytes, when the listing knows them. */
  readonly size?: number | undefined;
}

export function isImageName(name: string): boolean {
  const lower = name.toLowerCase();
  return IMAGE_EXTENSIONS.some((extension) => lower.length > extension.length && lower.endsWith(extension));
}

const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

/** The images among the entries in name order; `isCurrent` names the one shown now. */
export function imageSiblings<P>(
  entries: readonly ListedEntry<P>[],
  isCurrent: (entry: ListedEntry<P>) => boolean,
): ListedEntry<P>[] {
  return entries
    .filter((entry) => entry.kind === "file" && isImageName(entry.displayName))
    .filter((entry) => !entry.isHidden || isCurrent(entry))
    .sort((a, b) => collator.compare(a.displayName, b.displayName));
}
