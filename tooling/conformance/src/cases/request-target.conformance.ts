import { API_PREFIX, ApiErrorSchema } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { useTestedCore } from "../harness/core.ts";
import { overSocket, type SocketAnswer } from "../harness/raw-socket.ts";
import { inMedia } from "../harness/requests.ts";

/** A request as it is written, by default the last one of its connection. */
function written(
  method: string,
  path: string,
  { body = "", headers = "", last = true }: { body?: string; headers?: string; last?: boolean } = {},
): string {
  const length = body === "" ? "" : `content-length: ${Buffer.byteLength(body)}\r\n`;
  const end = last ? "connection: close\r\n" : "";
  return `${method} ${API_PREFIX}${path} HTTP/1.1\r\nhost: fdash\r\n${headers}${length}${end}\r\n${body}`;
}

const CHANGE = "x-fdash: 1\r\ncontent-type: application/json\r\n";
const UPGRADE =
  "connection: Upgrade\r\nupgrade: websocket\r\nsec-websocket-version: 13\r\n" +
  "sec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n";
const newFolder = (name: string) => JSON.stringify({ parent: inMedia(), name });

function refused(answer: SocketAnswer | undefined): void {
  expect(answer?.status).toBe(400);
  const [head = "", body = ""] = answer?.rest.split("\r\n\r\n") ?? [];
  expect(head).toMatch(/^connection: close$/m);
  expect(ApiErrorSchema.parse(JSON.parse(body)).error.code).toBe("VALIDATION_ERROR");
}

// What asks for the login may read such a target otherwise than fdash, so it has to be none at all.
describe("a target with a #", () => {
  const core = useTestedCore();
  const statuses = async (...parts: string[]) =>
    (await overSocket(core(), parts)).map(({ status }) => status);

  it("is refused, whatever stands before and after it", async () => {
    for (const path of ["/roots#", "/roots#/../fs/cap", "/roots?a=b#c", "/nope#", "#/roots"]) {
      const answers = await overSocket(core(), [written("GET", path)]);
      expect(answers, path).toHaveLength(1);
      refused(answers[0]);
    }
    expect(await statuses(written("GET", "/roots"))).toEqual([200]);
  });

  it("is refused before a request that changes something is looked at", async () => {
    const body = newFolder("new");
    refused((await overSocket(core(), [written("POST", "/plans/mkdir#/a", { body, headers: CHANGE })]))[0]);
    refused((await overSocket(core(), [written("POST", "/plans/mkdir#/a", { body })]))[0]);
    expect(await statuses(written("POST", "/plans/mkdir", { body, headers: CHANGE }))).toEqual([200]);
  });

  it("opens no event connection", async () => {
    const upgrade = (path: string) => written("GET", path, { headers: UPGRADE, last: false });
    refused((await overSocket(core(), [upgrade("/events#/a")]))[0]);
    const [opened] = await overSocket(core(), [upgrade("/events")], (answers) => answers.length > 0);
    expect(opened?.status).toBe(101);
  });

  it("is refused as a later request of a connection too, sent after an answer or with the first", async () => {
    const first = written("GET", "/health", { last: false });
    const answers = await overSocket(core(), [first, written("GET", "/roots#/a", { last: false })]);
    expect(answers.map(({ status }) => status)).toEqual([200, 400]);
    refused(answers[1]);
    const body = newFolder("new");
    const post = written("POST", "/plans/mkdir", { body, headers: CHANGE, last: false });
    expect(await statuses(first + post + written("GET", "/roots#/a") + first)).toEqual([200, 200, 400]);
  });

  it("does not mean a # elsewhere", async () => {
    const plan = written("POST", "/plans/mkdir", {
      // No JSON, so refused as a body, but never taken for a request.
      body: `\r\n\r\nGET /a#b HTTP/1.1\r\n\r\n${newFolder("#1")}`,
      headers: CHANGE,
      last: false,
    });
    const referer = written("GET", "/health", { headers: "referer: http://fdash/#a\r\n" });
    const answers = await overSocket(core(), [plan + referer]);
    expect(answers.map(({ status }) => status)).toEqual([400, 200]);
    expect(answers[0]?.rest).toContain("noJson");
    const good = written("POST", "/plans/mkdir", { body: newFolder("#1"), headers: CHANGE, last: false });
    expect(await statuses(good + referer)).toEqual([200, 200]);
  });

  it("is not looked for in a body in chunks, but in the request after it", async () => {
    const body = newFolder("a#b");
    const chunks = `${body.length.toString(16)}\r\n${body}\r\n0\r\n\r\n`;
    const head = written("POST", "/plans/mkdir", {
      headers: `${CHANGE}transfer-encoding: chunked\r\n`,
      last: false,
    });
    const answers = await overSocket(core(), [head + chunks + head + chunks + written("GET", "/roots#/a")]);
    expect(answers.map(({ status }) => status)).toEqual([200, 200, 400]);
  });

  it("may have the escaped sign", async () => {
    expect(await statuses(written("GET", "/fs/stat?path=/media/a%23b"))).toEqual([404]);
    expect(await statuses(written("GET", "/roots%23/a"))).toEqual([404]);
  });
});
