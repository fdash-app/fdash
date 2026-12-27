import type { FramePage } from "@fdash-app/plugin-sdk/web";
import type { Shown } from "./picture.ts";
import { imageSiblings, type ListedEntry } from "./siblings.ts";

/**
 * The images around the shown one. At the ends `previous` or `next` is absent, and right after a step also the one
 * further on, until fdash has told it.
 */
export interface Around {
  /** From 0. */
  readonly index: number;
  readonly count: number;
  readonly first: Shown;
  readonly previous?: Shown | undefined;
  readonly next?: Shown | undefined;
  readonly last: Shown;
}

export type Step = -1 | 1 | "first" | "last";

/** What is around an image now; `undefined` when it is not known. It never rejects. */
export type ImageSteps = (shown: Shown) => Promise<Around | undefined>;

/** Folder pages read at most by {@link listImages} (a folder of 20 pages is far beyond a gallery). */
const MAX_LISTING_PAGES = 20;

const samePath = (a: Shown["path"], b: Shown["path"]) => JSON.stringify(a) === JSON.stringify(b);

/**
 * The images in the list the user sees, asked of fdash for every image (`FramePage.neighbours`). A host that does not
 * offer that gives them in name order, without the hidden ones and as the folder was at first. The manifest's `api` does
 * not rule such a host out: the core compares the version, but the call is a capability of the app that draws the page, and
 * the native desktop app does not offer it to this page, which it uses for images without renditions (GIF, SVG).
 */
export function imageSteps(page: Pick<FramePage, "neighbours" | "call">): ImageSteps {
  let listed: Promise<readonly Shown[]> | undefined;
  return async (shown) => {
    try {
      const told = await page.neighbours(shown.path);
      if (told !== undefined) return told;
      listed ??= listImages(page, shown);
      return aroundIn(await listed, shown);
    } catch {
      return undefined;
    }
  };
}

async function listImages(page: Pick<FramePage, "call">, shown: Shown): Promise<readonly Shown[]> {
  const folder = { ...shown.path, segments: shown.path.segments.slice(0, -1) };
  const entries: ListedEntry<Shown["path"]>[] = [];
  let cursor: string | undefined;
  for (let read = 0; read < MAX_LISTING_PAGES; read += 1) {
    const listing = await page.call("listDirectory", {
      path: folder,
      ...(cursor === undefined ? {} : { cursor }),
    });
    entries.push(...listing.entries);
    cursor = listing.cursor;
    if (listing.complete || cursor === undefined) break;
  }
  return imageSiblings(entries, (entry) => samePath(entry.path, shown.path)).map(
    ({ path, displayName, size }) => ({ path, displayName, ...(size === undefined ? {} : { size }) }),
  );
}

function aroundIn(images: readonly Shown[], shown: Shown): Around | undefined {
  const index = images.findIndex((image) => samePath(image.path, shown.path));
  const [first] = images;
  const last = images.at(-1);
  if (index < 0 || first === undefined || last === undefined) return undefined;
  return { index, count: images.length, first, previous: images[index - 1], next: images[index + 1], last };
}

/**
 * The image a step leads to, with what is known around it until its own answer comes; `undefined` at the ends (no wrap:
 * the end of the folder is felt).
 */
export function stepTo(
  { index, count, first, previous, next, last }: Around,
  from: Shown,
  step: Step,
): { readonly shown: Shown; readonly around: Around } | undefined {
  const known = { count, first, last };
  switch (step) {
    case "first":
      return index <= 0 ? undefined : { shown: first, around: { ...known, index: 0 } };
    case "last":
      return index >= count - 1 ? undefined : { shown: last, around: { ...known, index: count - 1 } };
    case 1:
      return next && { shown: next, around: { ...known, index: index + 1, previous: from } };
    case -1:
      return previous && { shown: previous, around: { ...known, index: index - 1, next: from } };
  }
}
