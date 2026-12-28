import { readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { API_PREFIX, encodeQuery, PUBLIC_PREFIX, type RouteName, routes } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { useTestedCore } from "../harness/core.ts";
import { rawRequest, refusal } from "../harness/requests.ts";

type PublicRouteName = {
  [N in RouteName]: (typeof routes)[N]["path"] extends `${typeof PUBLIC_PREFIX}/${string}` ? N : never;
}[RouteName];

/** What each route below the public prefix is asked beside its token. */
const QUESTIONS: Readonly<Record<Exclude<PublicRouteName, "pluginAsset">, Readonly<Record<string, string>>>> =
  {
    capabilityContent: {},
    renditionContent: {},
    textLines: { encoding: "utf-8", line: "1" },
    textMatches: { encoding: "utf-8", query: "a", limit: "1" },
  };

const PUBLIC = `${API_PREFIX}${PUBLIC_PREFIX}`;

/** A proxy with a login lets everything below `/api/v1/public/` pass (brief 12), so fdash itself has to refuse there. */
describe("what passes the login of a proxy", { timeout: 60_000 }, () => {
  const core = useTestedCore({
    plugins: true,
    prepare: ({ media }) => writeFile(join(media, "secret.txt"), "secret"),
  });
  const get = (path: string) => rawRequest(core(), "GET", path);

  it.each(Object.entries(QUESTIONS))("answers %s only to a token of fdash", async (name, question) => {
    const { path } = routes[name as keyof typeof QUESTIONS];
    const ask = (token: Readonly<Record<string, string>>) =>
      core().request(`${path}${encodeQuery({ ...token, ...question })}`);
    await refusal(await ask({}), 400, "VALIDATION_ERROR");
    await refusal(await ask({ path: "/media/secret.txt" }), 400, "VALIDATION_ERROR");
    const made = Buffer.from(JSON.stringify({ path: "/media/secret.txt", user: "owner" })).toString(
      "base64url",
    );
    for (const token of [`${made}.${"A".repeat(43)}`, `${made}.`, made]) {
      const answer = await ask({ token });
      expect([400, 403], token).toContain(answer.status);
      expect(await answer.text()).not.toContain("secret.txt");
    }
  });

  it("tells nothing about what is not there", async () => {
    const page = "/plugins/pages/1.0.0/assets/ui";
    for (const path of [
      "",
      "/",
      "/fs",
      "/fs/list?path=%2Fmedia",
      "/files",
      "/files/list?path=%2Fmedia",
      "/files/content/more",
      "/plugins",
      "/plugins/pages",
      "/plugins/missing/1.0.0/assets/ui/index.html",
      "/plugins/pages/9.9.9/assets/ui/index.html",
      `${page}/missing.js`,
    ]) {
      const { status, body } = await get(`${PUBLIC}${path}`);
      expect([path, status]).toEqual([path, 404]);
      const { error } = JSON.parse(body) as { error: { code: string; message: string } };
      expect([path, error.code]).toEqual([path, "NOT_FOUND"]);
      // Neither where the files lie nor which plugins there are: at most what was asked.
      expect(body).not.toContain(core().media.split(/[\\/]/).at(-2));
      expect(["No such plugin file", `No route GET ${PUBLIC}${path}`]).toContain(error.message);
    }
    expect((await get(`${PUBLIC}${page}/index.html`)).status).toBe(200);
  });

  // Authelia decodes a path and follows its `..` before it compares it with the prefix, Zoraxy decodes it twice.
  it("is not what only looks public to a proxy", async () => {
    for (const path of [
      "/me/data/bookmarks/..%2f..%2f..%2fpublic%2fa",
      "/jobs/..%2fpublic%2fa",
      "/plugins/pages/screens/..%2f..%2f..%2fpublic%2fa",
      "/jobs/..%2f..%2f..%2fapi%2fv2%2fpublic%2fa",
      "/jobs/..%252fpublic%252fa",
      "/jobs/%252e%252e%252fpublic%252fa",
      "/me/data/bookmarks/..%5c..%5c..%5cpublic%5ca",
    ])
      for (const method of ["GET", "PUT", "POST", "DELETE"]) {
        const answer = await rawRequest(core(), method, `${API_PREFIX}${path}`, { "x-fdash": "1" });
        // Refused as a path where the method has a route, else there is none.
        expect([400, 404], `${method} ${path}`).toContain(answer.status);
        expect(answer.body).toMatch(/"message":"(Malformed request: a broken escape|No route )/);
      }
    const job = await get(`${API_PREFIX}/jobs/..%2fpublic%2fa`);
    expect([job.status, job.body]).toEqual([400, expect.stringContaining("VALIDATION_ERROR")]);
  });

  it("leads nowhere else, however the path is written", async () => {
    const listing = `${API_PREFIX}/fs/list?path=%2Fmedia`;
    expect((await get(listing)).body).toContain("secret.txt");
    const page = `${PUBLIC}/plugins/pages/1.0.0/assets`;
    const ways = ["..", "%2e%2e", "%2E%2E", ".%2e", "..%2f", "..%5c", "..;", "%252e%252e", "."].flatMap(
      (up) => [
        `${PUBLIC}/${up}/fs/list?path=%2Fmedia`,
        `${PUBLIC}/${up}/${up}/v1/fs/list?path=%2Fmedia`,
        `${page}/${up}/${up}/${up}/${up}/${up}/fs/list?path=%2Fmedia`,
        `${page}/ui/${up}/server.js`,
      ],
    );
    for (const path of [
      ...ways,
      `${PUBLIC}//fs/list?path=%2Fmedia`,
      `${API_PREFIX}//public/../fs/list?path=%2Fmedia`,
      `${PUBLIC}/fs%2flist?path=%2Fmedia`,
      `${PUBLIC}/%2e%2e%2ffs%2flist?path=%2Fmedia`,
      `${PUBLIC}ity/fs/list?path=%2Fmedia`,
      `/API/v1/public/../../../api/v1/fs/list?path=%2Fmedia`,
    ]) {
      const answer = await get(path);
      expect([400, 404], path).toContain(answer.status);
      expect(answer.body).not.toContain("secret.txt");
      expect(answer.body).not.toContain("compute");
    }
    expect(await readFile(join(core().media, "secret.txt"), "utf8")).toBe("secret");
  });
});
