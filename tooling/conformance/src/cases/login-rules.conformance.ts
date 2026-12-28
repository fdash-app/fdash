import { mkdir, writeFile } from "node:fs/promises";
import { join, posix } from "node:path";
import { API_PREFIX, ApiErrorSchema, type RouteContract, routes } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { useTestedCore } from "../harness/core.ts";
import { CSRF, rawRequest } from "../harness/requests.ts";

/** The rules of the example up to 0.13.0 for what needs no login; installations may keep them. */
const OLD_RULES = [/^\/api\/v1\/plugins\/[^/]+\/[^/]+\/assets\//, /^\/api\/v1\/fs\/cap([?].*)?$/];

/** Whether Authelia lets a target through: it compares the decoded path without dot segments, and the query as sent. */
function needsNoLogin(target: string): boolean {
  const [path = "", ...query] = target.split("?");
  const clean = posix.normalize(decodeURIComponent(path));
  const compared = query.length === 0 ? clean : `${clean}?${query.join("?")}`;
  return OLD_RULES.some((rule) => rule.test(compared));
}

const ENDINGS = [
  "?/assets/",
  "?/assets/x=1",
  "?a=b&/assets/",
  "?a=b?/assets/",
  "?a;b=c;/assets/",
  "?a/b/assets/",
  "?/x/assets/",
];
const ELSEWHERE = [
  "..%2Fplugins%2Fa%2Fb%2Fassets%2F",
  "..%2F..%2F..%2F..%2Fapi%2Fv1%2Fplugins%2Fa%2Fb%2Fassets%2Fx",
  "..%2f..%2Fplugins%2Fa%2Fb%2Fassets%2F",
  "x%2F..%2F..%2Fassets%2F",
  "..%2Ffs%2Fcap",
  "..%2F..%2Ffs%2Fcap",
  "%2E%2E%2F%2e%2e%2F..%2Ffs%2Fcap",
];

describe("the example's old rules for what needs no login", () => {
  const core = useTestedCore({ plugins: true });
  const status = async (method: string, path: string) => {
    const answer = await rawRequest(core(), method, API_PREFIX + path, method === "GET" ? {} : CSRF);
    if (answer.status === 400) ApiErrorSchema.parse(JSON.parse(answer.body));
    return answer.status;
  };

  it("open no other route", async () => {
    const own = new Set<RouteContract>([routes.pluginAsset, routes.capabilityContent]);
    const others = Object.values<RouteContract>(routes).filter((route) => !own.has(route));
    let tried = 0;
    for (const { method, path } of others) {
      const plain = path.replace(/:\w+/g, "pages");
      const last = path.replace(/:\w+$/, "%").replace(/:\w+/g, "pages");
      const targets = ENDINGS.map((ending) => plain + ending);
      if (last.endsWith("%")) targets.push(...ELSEWHERE.map((name) => last.slice(0, -1) + name));
      for (const target of targets.filter((target) => needsNoLogin(API_PREFIX + target))) {
        tried += 1;
        expect(await status(method, target), `${method} ${target}`).toBe(400);
      }
    }
    expect(tried).toBeGreaterThan(50);
  });

  it("are no reason to refuse a folder called assets or a file of a page", async () => {
    await mkdir(join(core().media, "assets"));
    await writeFile(join(core().media, "assets", "a.txt"), "a");
    expect(await status("GET", "/plugins/pages/file-url?path=%2Fmedia%2Fassets%2Fa.txt")).toBe(200);
    expect(await status("GET", "/fs/list?path=/media/assets")).toBe(200);
    expect(await status("GET", "/public/plugins/pages/1.0.0/assets/ui/index.html?/assets/")).toBe(200);
  });
});
