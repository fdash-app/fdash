import {
  API_PREFIX,
  type ClipboardLinkAppMessage,
  encodeQuery,
  formatPathText,
  jsonLines,
  type ListingItem,
  ListingItemSchema,
  MAX_PLAN_SOURCES,
  type PathSegmentDto,
  routes,
  type VfsPathDto,
} from "@fdash-app/contracts";

/** A file or folder of what is offered, as the helper takes it. */
type OfferedItem = Extract<ClipboardLinkAppMessage, { type: "clipboard.listed" }>["items"][number];

/**
 * Files without a path of the system, as another program asks for them when it pastes. `undefined`: they cannot be
 * given, and the program hears of a failure.
 */
export interface OfferedFiles {
  /** All of it, a folder before what is in it. */
  list(): Promise<readonly OfferedItem[] | undefined>;
  /** The bytes of the item `item` of the last list, from `from` on. */
  open(item: number, from: number, signal: AbortSignal): Promise<ReadableStream<Uint8Array> | undefined>;
}

export interface OfferedFilesDeps {
  /** A request to the core's API, as the `fdash:` scheme takes it. */
  readonly fetch: (request: Request) => Promise<Response>;
  /** Whether the core that gave the paths is still the one that runs: another one may name other places. */
  readonly current: () => boolean;
}

/** An item with where it is and what a listing says of it. */
interface Listed {
  readonly path: VfsPathDto;
  readonly item: OfferedItem;
}

interface Entry {
  readonly segment: PathSegmentDto;
  readonly kind: string;
  readonly size: number | null;
  readonly modified: number | undefined;
}

/** Cannot be given as a whole: nothing is left out in silence. */
class Refused extends Error {}

/** Folders that are listed at once. */
const AT_ONCE = 8;

const request = (route: string, query: Record<string, string>, signal?: AbortSignal, headers = {}) =>
  new Request(`fdash://app${API_PREFIX}${route}${encodeQuery(query)}`, {
    headers,
    ...(signal === undefined ? {} : { signal }),
  });

const same = (segment: PathSegmentDto): string => JSON.stringify(segment);

const inside = (folder: VfsPathDto, segment: PathSegmentDto): VfsPathDto => ({
  ...folder,
  segments: [...folder.segments, segment],
});

/** A name as it is; one that is not text cannot be given to another program. */
function nameOf(segment: PathSegmentDto): string {
  if (typeof segment !== "string") throw new Refused();
  return segment;
}

/**
 * The items `sources` and all that is in them, read from the core. It asks only for the content of a `VfsPath`, so
 * it does not matter what a path is in.
 */
export function offeredFiles(sources: readonly VfsPathDto[], deps: OfferedFilesDeps): OfferedFiles {
  let last: readonly Listed[] | undefined;

  const entries = async (folder: VfsPathDto): Promise<Entry[]> => {
    const path = formatPathText(folder);
    const response = await deps.fetch(request(routes.listDirectoryParts.path, { path, hidden: "true" }));
    if (!response.ok || response.body === null) throw new Refused();
    const found: Entry[] = [];
    for await (const value of jsonLines(response.body.getReader(), new TextDecoder())) {
      const line: ListingItem = ListingItemSchema.parse(value);
      if (line.type === "end") {
        if (line.count !== found.length) break;
        return found;
      }
      if (line.type === "error" || found.length > MAX_PLAN_SOURCES) break;
      if (line.type !== "part") continue;
      for (const [at, segment] of line.names.entries()) {
        const size = line.sizes[at] ?? null;
        found.push({ segment, kind: line.kinds.charAt(at), size, modified: line.times[at] });
      }
    }
    // Cut off, failed or too long.
    throw new Refused();
  };

  const listed = (path: VfsPathDto, names: readonly string[], entry: Entry): Listed => {
    // A link and what is neither file nor folder cannot be given.
    if (entry.kind !== "f" && entry.kind !== "d") throw new Refused();
    const folder = entry.kind === "d";
    const item: OfferedItem = {
      segments: [...names, nameOf(entry.segment)],
      folder,
      ...(folder || entry.size === null ? {} : { size: entry.size }),
      ...(entry.modified === undefined ? {} : { modified: entry.modified }),
    };
    return { path, item };
  };

  /** What `sources` are, from the listings of the folders they are in. */
  const top = async (): Promise<Listed[]> => {
    const folders = new Map<string, Promise<Entry[]>>();
    const found: Listed[] = [];
    for (const source of sources) {
      const segment = source.segments.at(-1);
      if (segment === undefined) throw new Refused();
      const folder = { ...source, segments: source.segments.slice(0, -1) };
      const key = formatPathText(folder);
      const listing = folders.get(key) ?? entries(folder);
      folders.set(key, listing);
      const names = await listing;
      const entry = names.find((each) => same(each.segment) === same(segment));
      if (entry === undefined) throw new Refused();
      found.push(listed(source, [], entry));
    }
    return found;
  };

  /** The whole tree, level by level. */
  const walk = async (): Promise<Listed[]> => {
    const all = await top();
    for (let from = 0; from < all.length; ) {
      const folders = all
        .slice(from)
        .filter(({ item }) => item.folder)
        .slice(0, AT_ONCE);
      const lastFolder = folders.at(-1);
      if (lastFolder === undefined) break;
      from = all.indexOf(lastFolder, from) + 1;
      const contents = await Promise.all(folders.map(({ path }) => entries(path)));
      for (const [at, { path, item }] of folders.entries()) {
        for (const entry of contents[at] ?? []) {
          all.push(listed(inside(path, entry.segment), item.segments, entry));
          if (all.length > MAX_PLAN_SOURCES) throw new Refused();
        }
      }
    }
    return all;
  };

  return {
    async list() {
      if (!deps.current()) return undefined;
      try {
        last = await walk();
      } catch {
        return undefined;
      }
      return deps.current() ? last.map(({ item }) => item) : undefined;
    },
    async open(item, from, signal) {
      const found = last?.[item];
      if (found === undefined || found.item.folder || !deps.current()) return undefined;
      const query = { path: formatPathText(found.path) };
      const range = from === 0 ? {} : { range: `bytes=${from}-` };
      const response = await deps.fetch(request(routes.content.path, query, signal, range));
      if (response.status === (from === 0 ? 200 : 206) && response.body !== null) return response.body;
      await response.body?.cancel();
      return undefined;
    },
  };
}
