import { afterEach, describe, expect, it, vi } from "vitest";
import { CoreTextFiles } from "./text-files.ts";

afterEach(() => vi.unstubAllGlobals());

const PATH = { rootId: "media", segments: ["a.txt"] };

function setup(respond: () => Response) {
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
  };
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
