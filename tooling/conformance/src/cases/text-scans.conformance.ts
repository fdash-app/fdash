import { appendFile, cp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { encodeQuery, formatPathText, routes, TextLinesItemSchema } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { useTestedCore } from "../harness/core.ts";
import { processesWith } from "../harness/processes.ts";
import { change, inMedia, refusal } from "../harness/requests.ts";
import {
  askEncoding,
  askFile,
  askLines,
  askMatches,
  lineOf,
  matchesOf,
  textToken,
} from "../harness/text-scans.ts";

/** Some of them, so that a file has several steps of the index (64 KiB). */
const ROW = "a line of the log\n";
const ROWS = 20_000;
/** "Příliš žluťoučký kůň úpěl" and a line feed in Windows-1250. */
const CZECH = Buffer.from("50f8ed6c699a209e6c759d6f75e86bfd206bf9f220fa70ec6c0a", "hex");

/** The core finds lines for the page of a plugin that shows only a part of a file (ADR-0051). */
describe("the lines of a large text", { timeout: 60_000 }, () => {
  const core = useTestedCore({
    plugins: true,
    async prepare({ media, plugins }) {
      await writeFile(join(media, "big.log"), ROW.repeat(ROWS));
      await writeFile(join(media, "a.txt"), "one\r\ntwo\n\nfour");
      await writeFile(join(media, "wide.txt"), Buffer.from("\ufeffone\ntwo\n", "utf16le"));
      await writeFile(join(media, "czech.txt"), CZECH);
      await writeFile(
        join(media, "czech.log"),
        Buffer.concat([Buffer.from("plain text\n".repeat(300_000)), CZECH]),
      );
      await writeFile(join(media, "a.arc"), JSON.stringify({ "in.txt": "x\ny\nz", "odd.txt": "a Č&=?% #" }));
      // The plugin of the pages once more, without the permission to read files.
      await cp(join(plugins, "pages"), join(plugins, "blind"), { recursive: true });
      const manifest = await readFile(join(plugins, "pages/manifest.json"), "utf8");
      const blind = manifest
        .replace('"id": "pages"', '"id": "blind"')
        .replaceAll('"pages.', '"blind.')
        .replace('"fs": "read"', '"fs": "none"');
      await writeFile(join(plugins, "blind/manifest.json"), blind);
    },
  });
  const line = async (path: string, question: Record<string, string>) =>
    lineOf(await askLines(core(), await textToken(core(), path), question));

  it("are found by their number and by a place in them, in a file of many steps", async () => {
    const size = ROW.length * ROWS;
    const byte = ROW.length * 14_999;
    const all = { lines: ROWS, size };
    expect(await line("/media/big.log", { line: "15000" })).toMatchObject({ line: 15_000, byte, size });
    expect(await line("/media/big.log", { byte: String(byte + 5) })).toMatchObject({ line: 15_000, byte });
    const last = { line: ROWS, byte: size - ROW.length, ...all };
    expect(await line("/media/big.log", { line: "999999999" })).toEqual(last);
    expect(await line("/media/big.log", { byte: String(size) })).toEqual(last);
  });

  it("are counted by line feeds in every encoding", async () => {
    const whole = { lines: 4, size: 14 };
    expect(await line("/media/a.txt", { line: "2" })).toEqual({ line: 2, byte: 5, ...whole });
    expect(await line("/media/a.txt", { line: "3" })).toEqual({ line: 3, byte: 9, ...whole });
    expect(await line("/media/a.txt", { byte: "4" })).toEqual({ line: 1, byte: 0, ...whole });
    const wide = await line("/media/wide.txt", { line: "2", encoding: "utf-16le" });
    expect(wide).toEqual({ line: 2, byte: 10, lines: 2, size: 18 });
  });

  const find = async (path: string, question: Record<string, string>) =>
    matchesOf(await askMatches(core(), await textToken(core(), path), question));

  it("are searched forward and back from a place, ignoring case unless told otherwise", async () => {
    const all = await find("/media/a.txt", { query: "O" });
    expect(all).toEqual({
      matches: [
        [0, 1],
        [7, 1],
        [11, 1],
      ],
      parts: [],
      end: { type: "end", size: 14 },
    });
    expect((await find("/media/a.txt", { query: "O", matchCase: "true" })).matches).toEqual([]);
    const from = (from: string) => find("/media/a.txt", { query: "o", limit: "1", from });
    expect((await from("1")).matches).toEqual([[7, 1]]);
    expect((await from("12")).matches).toEqual([]);
    const back = { query: "o", limit: "1", to: "11", direction: "back" };
    expect((await find("/media/a.txt", back)).matches).toEqual([[7, 1]]);
    const wide = await find("/media/wide.txt", { query: "two", encoding: "utf-16le" });
    expect(wide.matches).toEqual([[10, 6]]);
  });

  it.each([
    ["Czech", "ŽLUŤOUČKÝ žluťoučký", "Žluťoučký", 2],
    ["German", "STRAẞE straße STRASSE", "Straße", 2],
    ["Greek, with both small sigmas", "ΟΔΥΣΣΕΥΣ οδυσσευς οδυσσευσ", "Οδυσσευς", 3],
    ["Turkish: I with a dot is a letter of its own", "İstanbul istanbul ISTANBUL", "istanbul", 2],
    ["Turkish: so is i without one", "ırmak irmak IRMAK", "ırmak", 1],
  ])("ignore case letter for letter: %s", async (_language, text, query, count) => {
    await writeFile(join(core().media, "case.txt"), text);
    await writeFile(join(core().media, "case16.txt"), Buffer.from(text, "utf16le"));
    expect((await find("/media/case.txt", { query })).matches).toHaveLength(count);
    const wide = await find("/media/case16.txt", { query, encoding: "utf-16le" });
    expect(wide.matches).toHaveLength(count);
    const exact = await find("/media/case.txt", { query, matchCase: "true" });
    expect(exact.matches).toHaveLength(text.split(query).length - 1);
  });

  it("are searched and counted by parts in a file of several of them", async () => {
    const [size, part] = [ROW.length * 100_000, 1024 * 1024];
    await writeFile(join(core().media, "parts.log"), ROW.repeat(100_000));
    const { matches, parts, end } = await find("/media/parts.log", { query: "the log", limit: "0" });
    expect(matches).toEqual([]);
    expect(end).toEqual({ type: "end", size, matches: 100_000 });
    expect(parts.map(({ byte, bytes }) => [byte, bytes])).toEqual([
      [0, part],
      [part, size - part],
    ]);
    expect(parts.reduce((sum, { matches }) => sum + matches, 0)).toBe(100_000);
    const last = await find("/media/parts.log", { query: "the log", limit: "10000", direction: "back" });
    expect(last.matches).toHaveLength(10_000);
    expect(last.matches[0]).toEqual([size - 8, 7]);
  });

  it("are searched in an archive, and with what an address has to escape", async () => {
    const mount = { source: inMedia("a.arc"), providerId: "archive.arc" };
    const path = formatPathText({ rootId: "media", mount, segments: ["odd.txt"] });
    expect((await change(core(), "POST", "/mounts", { source: mount.source })).status).toBe(200);
    expect((await find(path, { query: "č&=?% #" })).matches).toEqual([[2, 8]]);
    expect((await find(path, { query: "č&=?% #", direction: "back" })).matches).toEqual([[2, 8]]);
  });

  it.each([
    { query: "" },
    { query: "a\nb" },
    { query: "a".repeat(1001) },
    { query: "a", limit: "10001" },
    { query: "a", from: "-1" },
    { query: "a", direction: "up" },
  ])("are not searched when the question is not one: %j", async (question) => {
    const token = await textToken(core(), "/media/a.txt");
    await refusal(await askMatches(core(), token, question), 400, "VALIDATION_ERROR");
  });

  it("are searched for a text of a thousand characters", async () => {
    await writeFile(join(core().media, "long.txt"), `x${"ž".repeat(1000)}`);
    expect((await find("/media/long.txt", { query: "Ž".repeat(1000) })).matches).toEqual([[1, 2000]]);
  });

  it("come as JSON lines that nothing on the way keeps back, for any origin", async () => {
    const token = await textToken(core(), "/media/a.txt");
    const response = await askLines(core(), token, { line: "2" }, { headers: { origin: "null" } });
    expect(Object.fromEntries(response.headers)).toMatchObject({
      "content-type": "application/x-ndjson",
      "cache-control": "no-store",
      "x-accel-buffering": "no",
      "access-control-allow-origin": "*",
    });
    await response.text();
    const head = await askLines(core(), token, { line: "2" }, { method: "HEAD" });
    expect(head.status).toBe(200);
  });

  it("are found in a file in an archive", async () => {
    const mount = { source: inMedia("a.arc"), providerId: "archive.arc" };
    const path = formatPathText({ rootId: "media", mount, segments: ["in.txt"] });
    expect((await change(core(), "POST", "/mounts", { source: mount.source })).status).toBe(200);
    expect(await line(path, { line: "3" })).toEqual({ line: 3, byte: 4, lines: 3, size: 5 });
  });

  it.skipIf(process.platform === "win32")("are those of the file a link leads to", async () => {
    await symlink("a.txt", join(core().media, "link.txt"));
    expect(await line("/media/link.txt", { line: "4" })).toMatchObject({ byte: 10, lines: 4 });
  });

  it("are those of the file as it is now", async () => {
    const file = join(core().media, "grows.log");
    await writeFile(file, ROW.repeat(ROWS));
    const token = await textToken(core(), "/media/grows.log");
    const last = async () => lineOf(await askLines(core(), token, { line: "99999999" }));
    expect((await last()).lines).toBe(ROWS);
    await appendFile(file, "more\nand more");
    expect((await last()).lines).toBe(ROWS + 2);
    const added = await askMatches(core(), token, { query: "more" });
    expect((await matchesOf(added)).matches).toHaveLength(2);
    await writeFile(file, "all\nnew\n");
    expect(await last()).toEqual({ line: 2, byte: 4, lines: 2, size: 8 });
    await rm(file);
    await refusal(await askLines(core(), token, { line: "1" }), 404, "NOT_FOUND");
  });

  it("need a token of their own", async () => {
    const path = "/media/a.txt";
    const token = await textToken(core(), path);
    const content = await core().request(`/public/files/content${encodeQuery({ token })}`);
    await refusal(content, 403, "PERMISSION_DENIED");
    const file = await core().request(`/plugins/pages/file-url${encodeQuery({ path })}`);
    const { token: other } = (await file.json()) as { token: string };
    for (const wrong of [other, `${token}x`])
      await refusal(await askLines(core(), wrong, { line: "1" }), 403, "PERMISSION_DENIED");
    expect((await change(core(), "POST", "/plugins/pages/disable")).status).toBe(200);
    await refusal(await askLines(core(), token, { line: "1" }), 403, "PERMISSION_DENIED");
    expect((await change(core(), "POST", "/plugins/pages/enable")).status).toBe(200);
  });

  it("are found for the user by the path of the file, for a plugin that may read files", async () => {
    const asked = { path: "/media/a.txt", plugin: "pages" };
    const found = await askFile(core(), "lines", { ...asked, line: "2" });
    // The answer is the user's, so no other origin reads it.
    expect(found.headers.get("access-control-allow-origin")).toBeNull();
    expect(found.headers.get("cross-origin-resource-policy")).toBe("same-origin");
    expect(await lineOf(found)).toEqual({ line: 2, byte: 5, lines: 4, size: 14 });
    const o = { ...asked, query: "o", limit: "1", direction: "back" };
    expect((await matchesOf(await askFile(core(), "matches", o))).matches).toEqual([[11, 1]]);
    const content = await core().request(`/fs/content${encodeQuery(asked)}`, {
      headers: { range: "bytes=5-7" },
    });
    expect([content.status, await content.text()]).toEqual([206, "two"]);
  });

  it("are read in the encoding that the core finds out, or in the one that is named", async () => {
    const encodingOf = async (question: Record<string, string>) =>
      routes.fileEncoding.response.parse(
        await (await askEncoding(core(), { plugin: "pages", ...question })).json(),
      );
    const czech = await encodingOf({ path: "/media/czech.txt" });
    expect(czech.encoding).toBe("windows-1250");
    expect(Array.from(czech.upper ?? "", (letter) => letter.codePointAt(0)).slice(0x18, 0x1f)).toEqual([
      0x98, 0x2122, 0x161, 0x203a, 0x15b, 0x165, 0x17e,
    ]);
    // Of a large file the part with a byte that is not ASCII tells it.
    const path = "/media/czech.log";
    expect((await encodingOf({ path, byte: String(300_000 * 11 + 1) })).encoding).toBe("windows-1250");
    expect(await encodingOf({ path })).toEqual({ encoding: "utf-8" });
    const named = await encodingOf({ path, encoding: "iso-8859-2" });
    expect([named.encoding, named.upper?.at(0x39)]).toEqual(["iso-8859-2", "š"]);
    const found = { path: "/media/czech.txt", plugin: "pages", encoding: "windows-1250", limit: "10" };
    const matches = await matchesOf(await askFile(core(), "matches", { ...found, query: "ŽLUŤ" }));
    expect(matches.matches).toEqual([[7, 4]]);
  });

  it("are not found by a path for a plugin that may not read files, is disabled or is unknown", async () => {
    const ask = (plugin: string, path = "/media/a.txt") => [
      core().request(`/fs/content${encodeQuery({ path, plugin })}`),
      askFile(core(), "lines", { path, plugin, line: "1" }),
      askFile(core(), "matches", { path, plugin, query: "o", limit: "0" }),
      askEncoding(core(), { path, plugin }),
      askEncoding(core(), { path, plugin, encoding: "windows-1250" }),
    ];
    for (const refused of ask("blind")) await refusal(await refused, 403, "PERMISSION_DENIED");
    for (const refused of ask("pages", "/media/none.txt")) await refusal(await refused, 404, "NOT_FOUND");
    for (const refused of ask("nobody")) expect((await refused).ok).toBe(false);
    expect((await change(core(), "POST", "/plugins/pages/disable")).status).toBe(200);
    for (const refused of ask("pages")) expect((await refused).ok).toBe(false);
    expect((await change(core(), "POST", "/plugins/pages/enable")).status).toBe(200);
    // A path does not do the work of a token, nor a token that of a path.
    const [path, plugin] = ["/media/a.txt", "pages"];
    const byPath = await core().request(
      `/public/files/text/lines${encodeQuery({ path, plugin, encoding: "utf-8", line: "1" })}`,
    );
    await refusal(byPath, 400, "VALIDATION_ERROR");
    const token = await textToken(core(), path);
    await refusal(await askFile(core(), "lines", { token, line: "1" }), 400, "VALIDATION_ERROR");
  });

  it.each([{}, { line: "1", byte: "1" }, { line: "0" }, { byte: "-1" }, { line: "1", encoding: "latin2" }])(
    "are not looked for when the question is not one: %j",
    async (question) => {
      const token = await textToken(core(), "/media/a.txt");
      await refusal(await askLines(core(), token, question), 400, "VALIDATION_ERROR");
    },
  );

  it("leave no job and no process behind", async () => {
    await line("/media/a.txt", { line: "2" });
    const jobs = routes.listJobs.response.parse(await (await core().request("/jobs")).json());
    expect(jobs.jobs).toEqual([]);
    await expect.poll(() => processesWith("--fdash-job=scan-"), { timeout: 10_000 }).toEqual([]);
  });

  it("are told with the schema of the contract", async () => {
    const response = await askLines(core(), await textToken(core(), "/media/a.txt"), { line: "1" });
    for (const text of (await response.text()).trimEnd().split("\n"))
      expect(TextLinesItemSchema.parse(JSON.parse(text))).toEqual(JSON.parse(text));
  });
});
