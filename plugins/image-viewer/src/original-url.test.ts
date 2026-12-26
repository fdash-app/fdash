import { describe, expect, it } from "vitest";
import { type UrlTools, withOriginalUrl } from "./original-url.ts";

function tools(status = 200) {
  const made: Blob[] = [];
  const revoked: string[] = [];
  const all: UrlTools = {
    fetch: () => Promise.resolve(new Response("<svg/>", { status })),
    createObjectUrl: (blob) => `blob:${String(made.push(blob))}`,
    revokeObjectUrl: (url) => void revoked.push(url),
  };
  return { all, made, revoked };
}
const draw = (src: string) => Promise.resolve(src);

describe("withOriginalUrl", () => {
  it("draws other pictures from their address", async () => {
    const { all, made } = tools();
    expect(await withOriginalUrl("a.svg.png", "/cap", draw, all)).toBe("/cap");
    expect(made).toEqual([]);
  });

  it("names an SVG what it is, and lets its bytes go once it is drawn or cannot be", async () => {
    const { all, made, revoked } = tools();
    expect(await withOriginalUrl("A.SVG", "/cap", draw, all)).toBe("blob:1");
    expect([made[0]?.type, await made[0]?.text()]).toEqual(["image/svg+xml", "<svg/>"]);
    const broken = () => Promise.reject(new Error("Loading error."));
    await expect(withOriginalUrl("a.svg", "/cap", broken, all)).rejects.toThrow("Loading error.");
    expect(revoked).toEqual(["blob:1", "blob:2"]);
  });

  it("fails when fdash does not answer with the file", async () => {
    const { all, made } = tools(403);
    await expect(withOriginalUrl("a.svg", "/cap", draw, all)).rejects.toThrow("403");
    expect(made).toEqual([]);
  });
});
