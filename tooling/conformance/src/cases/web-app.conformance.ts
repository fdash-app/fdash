import { gunzipSync } from "node:zlib";
import { describe, expect, it } from "vitest";
import { useTestedCore } from "../harness/core.ts";
import { rawRequest, refusal } from "../harness/requests.ts";

const PAGE = "<!doctype html><title>fdash</title>";
const SCRIPT = "export const answer = 42;";
const LARGE = "export const more = 1;\n".repeat(20_000);
/** What a browser says it wants when the user opens an address. */
const NAVIGATION = { accept: "text/html,application/xhtml+xml,*/*;q=0.8" };

describe("the web app", () => {
  const core = useTestedCore({
    web: {
      "index.html": PAGE,
      "sw.js": "",
      "assets/app-1a2b.js": SCRIPT,
      "assets/large-3c4d.js": LARGE,
      "assets/large-3c4d.js.map": JSON.stringify([LARGE]),
      ".secret": "hidden",
    },
  });
  const get = (path: string, headers: Readonly<Record<string, string>> = {}) =>
    fetch(`${core().origin}${path}`, { headers });

  it("is the page at the root and at every address of the app", async () => {
    for (const path of ["/", "/index.html", "/media/docs", "/media/a%20b"]) {
      const response = await get(path, NAVIGATION);
      expect(response.status, path).toBe(200);
      expect(response.headers.get("content-type"), path).toMatch(/^text\/html\b/);
      expect(await response.text(), path).toBe(PAGE);
    }
  });

  it("is not the answer to a missing file or to the API", async () => {
    await refusal(await get("/assets/gone.js"), 404, "NOT_FOUND");
    await refusal(await get("/api/v1/nope", NAVIGATION), 404, "NOT_FOUND");
  });

  it("is kept for good only where a name stands for its content", async () => {
    const cached = async (path: string) => (await get(path, NAVIGATION)).headers.get("cache-control");
    expect(await cached("/assets/app-1a2b.js")).toBe("public, max-age=31536000, immutable");
    for (const path of ["/", "/sw.js", "/media/docs"]) expect(await cached(path), path).toBe("no-cache");
  });

  it("runs only scripts and WebAssembly of its own and is never framed", async () => {
    const { headers } = await get("/", NAVIGATION);
    const policy = headers.get("content-security-policy");
    expect(policy).toContain("script-src 'self' 'wasm-unsafe-eval';");
    expect(policy).toContain("frame-ancestors 'none'");
    expect(headers.get("x-content-type-options")).toBe("nosniff");
    expect(headers.get("referrer-policy")).toBe("same-origin");
  });

  it("answers a version the browser has with 304, and a range with its part", async () => {
    const whole = await get("/assets/app-1a2b.js");
    expect(whole.headers.get("content-type")).toMatch(/javascript/);
    expect(await whole.text()).toBe(SCRIPT);
    const tag = whole.headers.get("etag") ?? "";
    // `fetch` adds `cache-control: no-cache`, as a browser does when it reloads past its cache.
    const reloaded = await get("/assets/app-1a2b.js", { "if-none-match": tag });
    expect([reloaded.status, await reloaded.text()]).toEqual([200, SCRIPT]);
    const known = await rawRequest(core(), "GET", "/assets/app-1a2b.js", { "if-none-match": tag });
    expect([known.status, known.body]).toEqual([304, ""]);
    const part = await get("/assets/app-1a2b.js", { range: "bytes=0-5" });
    expect([part.status, await part.text()]).toEqual([206, "export"]);
  });

  it("comes in gzip to those who take it, with the same headers and the same 304", async () => {
    const ask = (path: string, headers: Readonly<Record<string, string>> = {}, method = "GET") =>
      rawRequest(core(), method, path, headers);
    const gzip = { "accept-encoding": "br, gzip" };
    for (const path of ["/assets/large-3c4d.js", "/assets/large-3c4d.js.map"]) {
      const plain = await ask(path);
      const packed = await ask(path, gzip);
      const { "content-length": length, "accept-ranges": ranges, date: _, ...headers } = plain.headers;
      expect([length, ranges]).toEqual([String(plain.bytes.length), "bytes"]);
      expect(headers).toMatchObject({ vary: "accept-encoding" });
      expect(headers["content-encoding"]).toBeUndefined();
      const { date: _sent, "transfer-encoding": _how, ...packedHeaders } = packed.headers;
      expect(packedHeaders).toEqual({ ...headers, "content-encoding": "gzip" });
      expect(gunzipSync(packed.bytes).equals(plain.bytes)).toBe(true);
      expect(packed.bytes.length).toBeLessThan(plain.bytes.length / 3);
      const head = await ask(path, gzip, "HEAD");
      expect([head.status, head.bytes.length, head.headers["content-encoding"]]).toEqual([200, 0, "gzip"]);
      expect(head.headers["content-length"]).toBeUndefined();
      // Whichever form the browser has, its version is the same.
      const tag = { "if-none-match": String(plain.headers.etag) };
      for (const encoding of [{}, gzip]) {
        const known = await ask(path, { ...tag, ...encoding });
        expect([known.status, known.bytes.length]).toEqual([304, 0]);
        expect(known.headers["content-encoding"]).toBeUndefined();
        expect(known.headers).toMatchObject({
          etag: headers.etag,
          vary: "accept-encoding",
          "cache-control": headers["cache-control"],
        });
      }
      // A part is one of the plain bytes.
      const part = await ask(path, { ...gzip, range: "bytes=2-2001" });
      expect([part.status, part.headers["content-encoding"]]).toEqual([206, undefined]);
      expect(part.headers).toMatchObject({ vary: "accept-encoding", "content-length": "2000" });
      expect(part.bytes.equals(plain.bytes.subarray(2, 2002))).toBe(true);
    }
    const small = await ask("/assets/app-1a2b.js", gzip);
    expect([small.headers["content-encoding"], small.body]).toEqual([undefined, SCRIPT]);
  });

  it("never serves a hidden file or one outside of its folder", async () => {
    for (const path of ["/.secret", "/../media", "/%2e%2e/media", "/assets/..%2f.secret"]) {
      const answer = await rawRequest(core(), "GET", path);
      expect(answer.status, path).toBeGreaterThanOrEqual(400);
      expect(answer.body, path).not.toContain("hidden");
    }
  });
});
