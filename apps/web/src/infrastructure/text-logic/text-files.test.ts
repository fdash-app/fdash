import { afterEach, describe, expect, it, vi } from "vitest";
import { CoreTextFiles } from "./text-files.ts";

afterEach(() => vi.unstubAllGlobals());

const PATH = { rootId: "media", segments: ["a.txt"] };

const api = { ok: false, error: { kind: "api", code: "PERMISSION_DENIED", message: "why" } } as const;
const away = { ok: false, error: { kind: "network", message: "not reached" } } as const;
const root = (writable: boolean) => ({ ok: true, value: { capabilities: { writable } } }) as const;
const entry = (mode?: number) => ({ ok: true, value: mode === undefined ? {} : { mode } }) as const;

function setup(respond: () => Response, place: { root?: object; entry?: object } = {}) {
  const asked: string[] = [];
  vi.stubGlobal("fetch", (address: string) => {
    asked.push(address);
    return Promise.resolve().then(respond);
  });
  const fileEncoding = vi.fn(async () => ({
    ok: true as const,
    value: { encoding: "windows-1250" as const, upper: "x".repeat(128) },
  }));
  const client = {
    streamUrl: (path: string, query: Readonly<Record<string, string>>) =>
      `${path}?${new URLSearchParams(query).toString()}`,
    fileEncoding,
    getRoot: vi.fn(async () => place.root ?? root(true)),
    stat: vi.fn(async () => place.entry ?? entry()),
  } as unknown as ConstructorParameters<typeof CoreTextFiles>[0];
  return { files: new CoreTextFiles(client, "editor"), asked, fileEncoding };
}

const refusal = (status: number, code: string) => () =>
  Response.json({ error: { code, message: "why" } }, { status });

describe("the bytes of a text to edit", () => {
  it("are read of the core for the plugin, all or none", async () => {
    const { files, asked } = setup(() => new Response("abc"));
    expect(await files.read(PATH, 3)).toEqual({ is: "there", bytes: new TextEncoder().encode("abc") });
    expect(asked).toEqual(["/fs/content?path=%2Fmedia%2Fa.txt&plugin=editor"]);
    expect(await files.read(PATH, 2)).toEqual({ is: "tooLarge" });
  });

  it("tell a file that is gone and one that is refused from a core that is not reached", async () => {
    expect(await setup(refusal(404, "NOT_FOUND")).files.read(PATH, 3)).toEqual({ is: "gone" });
    const refused = await setup(refusal(403, "PERMISSION_DENIED")).files.read(PATH, 3);
    expect(refused).toEqual({ is: "refused", why: "why" });
    const proxy = () => new Response("<h1>Bad gateway</h1>", { status: 502 });
    expect(await setup(proxy).files.read(PATH, 3)).toEqual({ is: "away" });
    const cut = () => {
      throw new TypeError("Failed to fetch");
    };
    expect(await setup(cut).files.read(PATH, 3)).toEqual({ is: "away" });
  });

  it("cannot be changed in a place that is only read, nor when nobody may write to the file", async () => {
    const isReadOnly = (place: { root?: object; entry?: object }) =>
      setup(() => new Response(""), place).files.isReadOnly(PATH);
    expect(await isReadOnly({})).toBe(false);
    expect(await isReadOnly({ root: root(false) })).toBe(true);
    expect(await isReadOnly({ entry: entry(0o100_444) })).toBe(true);
    // Whether that is this user only a save tells.
    expect(await isReadOnly({ entry: entry(0o100_644) })).toBe(false);
    expect(await isReadOnly({ root: root(false), entry: api })).toBe(true);
    expect(await isReadOnly({ root: api, entry: api })).toBe(false);
    expect(await isReadOnly({ root: away })).toBeUndefined();
    expect(await isReadOnly({ entry: away })).toBeUndefined();
  });

  it("come with their digest when they are those that the steps begin from", async () => {
    const { files, asked } = setup(() => new Response("abc", { headers: { etag: '"5f"' } }));
    expect(await files.original("c1")).toEqual({ bytes: new TextEncoder().encode("abc"), sha256: "5f" });
    expect(asked).toEqual(["/changed-files/c1/original?"]);
    expect(await setup(refusal(404, "NOT_FOUND")).files.original("c1")).toBe("gone");
    expect(await setup(() => new Response("", { status: 503 })).files.original("c1")).toBeUndefined();
  });

  it("are read as they say themselves, and the core is asked only for the rest", async () => {
    const { files, fileEncoding } = setup(() => new Response(""));
    expect(await files.lettersOf(PATH, new TextEncoder().encode("č"))).toEqual({ encoding: "utf-8" });
    expect(await files.lettersOf(PATH, Uint8Array.of(0xff, 0xfe, 97, 0))).toEqual({ encoding: "utf-16le" });
    expect(await files.lettersIn(PATH, "utf-16be")).toEqual({ encoding: "utf-16be" });
    expect(fileEncoding).not.toHaveBeenCalled();
    expect(await files.lettersOf(PATH, Uint8Array.of(0xe8))).toMatchObject({ encoding: "windows-1250" });
    await files.lettersIn(PATH, "iso-8859-2");
    const query = { path: "/media/a.txt", plugin: "editor" };
    expect(fileEncoding.mock.calls).toEqual([[{ query }], [{ query: { ...query, encoding: "iso-8859-2" } }]]);
  });
});
