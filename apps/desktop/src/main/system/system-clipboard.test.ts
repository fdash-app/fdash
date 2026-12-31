import { PassThrough } from "node:stream";
import { LINK_MESSAGE, LinkFrameDecoder, LinkFrameEncoder } from "@fdash-app/contracts";
import { afterEach, describe, expect, it, vi } from "vitest";
import { CLIPBOARD_TIMEOUT_MS, type HelperProcess } from "./helper-clipboard.ts";
import type { OfferedFiles } from "./offered-files.ts";
import { type SystemClipboardDeps, systemClipboardOf } from "./system-clipboard-of.ts";

type Answer = (question: Record<string, unknown>) => object | string | undefined;

/** A helper that answers as `answer` says; `undefined` leaves a question open. */
function fakeHelper(answer: Answer) {
  const stdin = new PassThrough();
  const stdout = new PassThrough();
  const encoder = new LinkFrameEncoder();
  const asked: Record<string, unknown>[] = [];
  let ended: (() => void) | undefined;
  const streams: string[] = [];
  const say = (said: object | string): void => {
    const reply = Buffer.from(typeof said === "string" ? said : JSON.stringify(said));
    stdout.write(Buffer.concat([encoder.header(LINK_MESSAGE, 0, reply.length), reply]));
  };
  const parts: Uint8Array[] = [];
  const decoder = new LinkFrameDecoder({
    message: (bytes, last) => {
      parts.push(bytes.slice());
      if (!last) return;
      const question = JSON.parse(Buffer.concat(parts.splice(0)).toString("utf8")) as Record<string, unknown>;
      asked.push(question);
      const said = answer(question);
      if (said !== undefined) say(said);
    },
    data: (stream, bytes) => streams.push(`${stream} ${Buffer.from(bytes).toString("utf8")}`),
    end: (stream) => streams.push(`${stream} end`),
    abort: (stream) => streams.push(`${stream} abort`),
    credit: () => undefined,
    close: () => undefined,
    invalid: () => undefined,
  });
  stdin.on("data", (chunk: Buffer) => decoder.push(chunk));
  const process: HelperProcess = {
    stdin,
    stdout,
    once: (event, listener) => {
      if (event === "exit") ended = listener;
    },
    kill: vi.fn(),
  };
  return { process, asked, stdin, say, streams, exit: () => ended?.() };
}

function setup(answers: readonly Answer[], overrides: Partial<SystemClipboardDeps> = {}) {
  const helpers: ReturnType<typeof fakeHelper>[] = [];
  const spawn = vi.fn((_executable: string) => {
    const helper = fakeHelper(answers[helpers.length] ?? (() => undefined));
    helpers.push(helper);
    return helper.process;
  });
  const append = vi.fn(async (_file: string, _line: string) => undefined);
  const onProblem = vi.fn();
  const clipboard = systemClipboardOf({
    platform: "win32",
    packaged: true,
    appDir: "app",
    env: {},
    spawn,
    append,
    onProblem,
    asked: false,
    fromOtherProgram: async () => undefined,
    ...overrides,
  });
  return { clipboard, helpers, spawn, append, onProblem };
}

const written: Answer = ({ id }) => ({ type: "clipboard.written", id });
const files = { mode: "cut", record: "{}", paths: ["C:\\a"] } as const;

afterEach(() => vi.useRealTimers());

describe("the clipboard of Windows", () => {
  it("starts the helper at the first use and keeps it", async () => {
    const answer: Answer = (question) =>
      question.type === "clipboard.read"
        ? { type: "clipboard.content", id: question.id, token: 7, mode: "copy", paths: ["C:\\a"] }
        : { type: "clipboard.cleared", id: question.id, cleared: true };
    const { clipboard, spawn, helpers } = setup([answer]);
    expect(spawn).not.toHaveBeenCalled();
    await expect(clipboard?.read()).resolves.toEqual({
      ok: true,
      token: 7,
      files: { mode: "copy", paths: ["C:\\a"] },
    });
    await expect(clipboard?.clear(7)).resolves.toBeUndefined();
    expect(spawn).toHaveBeenCalledExactlyOnceWith(expect.stringMatching(/^app.fdash-clipboard\.exe$/));
    expect(helpers[0]?.asked).toEqual([
      { type: "clipboard.read", id: 1 },
      { type: "clipboard.clear", id: 2, token: 7 },
    ]);
    clipboard?.dispose();
    expect(helpers[0]?.stdin.writableEnded).toBe(true);
  });

  it("answers what the helper asks of an offer while it is pasted", async () => {
    const { clipboard, helpers, onProblem } = setup([
      (question) => (question.type === "clipboard.offer" ? written(question) : undefined),
    ]);
    const offered: OfferedFiles = {
      list: async () => [{ segments: ["a.txt"], folder: false, size: 3 }],
      open: async () => new Response("abc").body ?? undefined,
    };
    await expect(clipboard?.offer("{}", offered)).resolves.toBeUndefined();
    const helper = helpers[0];
    expect(helper?.asked).toEqual([{ type: "clipboard.offer", record: "{}", id: 1 }]);
    helper?.say({ type: "clipboard.list", offer: 1, request: 1 });
    await vi.waitFor(() => expect(helper?.asked).toHaveLength(2));
    expect(helper?.asked[1]).toMatchObject({ type: "clipboard.listed", request: 1 });
    helper?.say({ type: "clipboard.open", offer: 1, request: 2, item: 0, from: 0 });
    await vi.waitFor(() => expect(helper?.streams).toEqual(["2 abc", "2 end"]));
    helper?.say({ type: "clipboard.released", offer: 1 });
    helper?.say({ type: "clipboard.list", offer: 1, request: 3 });
    await vi.waitFor(() => expect(helper?.asked[2]).toEqual({ type: "clipboard.refused", request: 3 }));
    expect(onProblem).not.toHaveBeenCalled();
  });

  it("says what the helper says", async () => {
    const busy: Answer = ({ id }) => ({ type: "clipboard.failed", id, reason: "busy" });
    const { clipboard } = setup([busy]);
    await expect(clipboard?.write(files)).resolves.toBe("busy");
    await expect(clipboard?.read()).resolves.toEqual({ ok: false, reason: "busy" });
  });

  it("kills a helper that does not answer and starts another for the next question", async () => {
    vi.useFakeTimers();
    const { clipboard, helpers, onProblem } = setup([() => undefined, written]);
    const first = clipboard?.write(files);
    const second = clipboard?.write(files);
    await vi.advanceTimersByTimeAsync(CLIPBOARD_TIMEOUT_MS);
    await expect(first).resolves.toBe("failed");
    await expect(second).resolves.toBeUndefined();
    expect(helpers[0]?.process.kill).toHaveBeenCalledWith("SIGKILL");
    expect(helpers).toHaveLength(2);
    expect(onProblem).toHaveBeenCalledExactlyOnceWith("The clipboard helper did not answer in time");
  });

  it("fails the question of a helper that ends or answers wrongly, without naming a path", async () => {
    const { clipboard, helpers, onProblem } = setup([
      () => "no JSON",
      ({ id }) => ({ type: "clipboard.written", id: Number(id) + 1 }),
      () => undefined,
    ]);
    await expect(clipboard?.write(files)).resolves.toBe("failed");
    await expect(clipboard?.write(files)).resolves.toBe("failed");
    const third = clipboard?.write(files);
    await vi.waitFor(() => expect(helpers[2]?.asked).toHaveLength(1));
    helpers[2]?.exit();
    await expect(third).resolves.toBe("failed");
    expect(JSON.stringify(onProblem.mock.calls)).not.toContain("C:");
  });

  it("answers failed when the helper cannot be started", async () => {
    const spawn = () => {
      throw new Error("no such file");
    };
    const { clipboard } = setup([], { spawn });
    await expect(clipboard?.write(files)).resolves.toBe("failed");
  });

  it("runs only its own helper when packaged", async () => {
    const env = { FDASH_DESKTOP_CLIPBOARD_EXECUTABLE: "elsewhere", FDASH_DESKTOP_SYSTEM_RECORD: "record" };
    const { clipboard, spawn, append } = setup([written], { env });
    await clipboard?.write(files);
    expect(spawn.mock.calls[0]?.[0]).not.toBe("elsewhere");
    expect(append).not.toHaveBeenCalled();
    const unpacked = setup([written], {
      env: { FDASH_DESKTOP_CLIPBOARD_EXECUTABLE: "elsewhere" },
      packaged: false,
    });
    await unpacked.clipboard?.write(files);
    expect(unpacked.spawn).toHaveBeenCalledWith("elsewhere");
  });
});

describe("the app from source", () => {
  const from = (overrides: Partial<SystemClipboardDeps>) =>
    setup([], { packaged: false, ...overrides }).clipboard;

  it("has no helper unless it was started to use the clipboard", () => {
    // A test with a forgotten record reaches no clipboard.
    expect(from({})).toBeUndefined();
    expect(from({ env: { FDASH_DESKTOP_SYSTEM_RECORD: "" } })).toBeUndefined();
    expect(from({ env: { FDASH_DESKTOP_CLIPBOARD_EXECUTABLE: "" } })).toBeUndefined();
    expect(from({ asked: true })).toBeDefined();
  });
});

describe("the clipboard elsewhere", () => {
  it("is not offered on Linux", () => {
    expect(setup([], { platform: "linux" }).clipboard).toBeUndefined();
  });

  it("is a recorder in a test, on any system, and clears only the state it was read in", async () => {
    const env = { FDASH_DESKTOP_SYSTEM_RECORD: "record" };
    const { clipboard, spawn, append } = setup([], { env, packaged: false, platform: "linux" });
    await clipboard?.write(files);
    await clipboard?.clear(0);
    await expect(clipboard?.read()).resolves.toEqual({ ok: true, files, token: 1 });
    await clipboard?.clear(1);
    await expect(clipboard?.read()).resolves.toMatchObject({ files: { paths: [] }, token: 2 });
    expect(spawn).not.toHaveBeenCalled();
    expect(append.mock.calls.map(([, line]) => (JSON.parse(line) as { how: string }).how)).toEqual([
      "clipboard.write",
      "clipboard.clear",
      "clipboard.read",
      "clipboard.clear",
      "clipboard.read",
    ]);
  });
});
