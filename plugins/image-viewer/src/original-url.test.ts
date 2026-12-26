import { fileAccess } from "@fdash-app/plugin-sdk/web";
import { describe, expect, it } from "vitest";
import { MAX_SVG_BYTES, SvgTooLarge, type UrlTools, withOriginalUrl } from "./original-url.ts";

function setup(answer: () => Response = () => new Response("<svg/>")) {
  const made: Blob[] = [];
  const revoked: string[] = [];
  const read: string[] = [];
  const tools: UrlTools = {
    fetch: (url, signal) => {
      read.push(url);
      return signal.aborted ? Promise.reject(new Error("Aborted.")) : Promise.resolve(answer());
    },
    createObjectUrl: (blob) => `blob:${String(made.push(blob))}`,
    revokeObjectUrl: (url) => void revoked.push(url),
  };
  let asked = 0;
  const page = {
    fileUrl: () => {
      asked += 1;
      return Promise.resolve({ url: `/cap${String(asked)}`, expiresInSeconds: 3600 });
    },
  };
  const leaving = new AbortController();
  const file = (name: string) => ({
    name,
    access: fileAccess(page, { rootId: "work", segments: [name] }),
    signal: leaving.signal,
  });
  return { tools, made, revoked, read, leaving, file };
}
const draw = (src: string) => Promise.resolve(src);

describe("withOriginalUrl", () => {
  it("draws other pictures from their address, and from a new one when that fails", async () => {
    const { tools, made, read, file } = setup();
    const drawn: string[] = [];
    const second = (src: string) => {
      drawn.push(src);
      return drawn.length === 1 ? Promise.reject(new Error("Loading error.")) : draw(src);
    };
    expect(await withOriginalUrl(file("a.svg.png"), second, tools)).toBe("/cap2");
    expect([drawn, made, read]).toEqual([["/cap1", "/cap2"], [], []]);
  });

  it("names an SVG what it is, and lets its bytes go once it is drawn", async () => {
    const { tools, made, revoked, file } = setup();
    expect(await withOriginalUrl(file("A.SVG"), draw, tools)).toBe("blob:1");
    expect([made[0]?.type, await made[0]?.text()]).toEqual(["image/svg+xml", "<svg/>"]);
    expect(revoked).toEqual(["blob:1"]);
  });

  it("reads an SVG that cannot be drawn once", async () => {
    const { tools, revoked, read, file } = setup();
    const broken = () => Promise.reject(new Error("Loading error."));
    await expect(withOriginalUrl(file("a.svg"), broken, tools)).rejects.toThrow("Loading error.");
    expect([read, revoked]).toEqual([["/cap1"], ["blob:1"]]);
  });

  it("asks for a new address when that of an SVG has expired, and fails when it does not help", async () => {
    const { tools, made, read, file } = setup(() => new Response("", { status: 403 }));
    await expect(withOriginalUrl(file("a.svg"), draw, tools)).rejects.toThrow("403");
    expect([read, made]).toEqual([["/cap1", "/cap2"], []]);
  });

  it("does not read an SVG that says it is too large", async () => {
    let cancelled = false;
    const body = new ReadableStream({
      cancel: () => {
        cancelled = true;
      },
    });
    const headers = { "content-length": String(MAX_SVG_BYTES + 1) };
    const { tools, made, file } = setup(() => new Response(body, { headers }));
    await expect(withOriginalUrl(file("a.svg"), draw, tools)).rejects.toThrow(SvgTooLarge);
    expect([cancelled, made]).toEqual([true, []]);
  });

  it("draws an SVG of the largest size, and none above it when the length is not said", async () => {
    let size = MAX_SVG_BYTES;
    const { tools, file } = setup(() => new Response(new Uint8Array(size)));
    expect(await withOriginalUrl(file("a.svg"), draw, tools)).toBe("blob:1");
    size += 1;
    await expect(withOriginalUrl(file("a.svg"), draw, tools)).rejects.toThrow(SvgTooLarge);
  });

  it("stops reading an SVG when another picture is shown", async () => {
    const { tools, made, leaving, file } = setup();
    leaving.abort();
    await expect(withOriginalUrl(file("a.svg"), draw, tools)).rejects.toThrow("Aborted.");
    expect(made).toEqual([]);
  });
});
