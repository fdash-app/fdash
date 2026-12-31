import { decodeQuery, type PathSegmentDto } from "@fdash-app/contracts";

/**
 * A core that answers the listings and the content of an invented tree, as the `fdash:` scheme does. Keys are the
 * text forms of paths; a folder's value are its entries.
 */
export interface FakeEntry {
  readonly name: PathSegmentDto;
  /** `f`ile, `d`irectory, `s`ymlink or `o`ther. */
  readonly kind: "f" | "d" | "s" | "o";
  readonly text?: string;
}

export function fakeFilesCore(folders: Readonly<Record<string, readonly FakeEntry[]>>) {
  const requests: Request[] = [];
  /** How the listing of a folder is spoiled: without its last line, or ending in an error. */
  const spoiled = new Map<string, "cut" | "error">();
  const content = (path: string): string | undefined => {
    const slash = path.lastIndexOf("/");
    const folder = path.slice(0, slash).replace(/:$/, ":/");
    return folders[folder]?.find((entry) => entry.name === path.slice(slash + 1))?.text;
  };
  const listing = (path: string): Response => {
    const entries = folders[path];
    if (entries === undefined) return new Response("{}", { status: 404 });
    const part = {
      type: "part",
      names: entries.map(({ name }) => name),
      kinds: entries.map(({ kind }) => kind).join(""),
      sizes: entries.map(({ text }) => text?.length ?? null),
      times: entries.map(() => 1000),
    };
    const lines: object[] = [
      { type: "start", path: { rootId: "work", segments: [] } },
      ...(entries.length === 0 ? [] : [part]),
    ];
    const how = spoiled.get(path);
    if (how === "error") lines.push({ type: "error", error: { error: { code: "INTERNAL", message: "" } } });
    else if (how === undefined) lines.push({ type: "end", count: entries.length, tag: "t" });
    return new Response(lines.map((line) => `${JSON.stringify(line)}\n`).join(""));
  };
  const fetch = async (request: Request): Promise<Response> => {
    requests.push(request);
    const url = new URL(request.url);
    const path = decodeQuery(url.search.slice(1))?.path ?? "";
    if (url.pathname.endsWith("/fs/list/parts")) return listing(path);
    const text = content(path);
    if (text === undefined) return new Response("{}", { status: 404 });
    const range = /^bytes=(\d+)-$/.exec(request.headers.get("range") ?? "");
    return range === null ? new Response(text) : new Response(text.slice(Number(range[1])), { status: 206 });
  };
  return { fetch, requests, spoiled };
}
