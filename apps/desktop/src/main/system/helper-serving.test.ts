import {
  LINK_ABORT,
  LINK_DATA,
  LINK_END,
  LINK_WINDOW_BYTES,
  MAX_LINK_DATA_BYTES,
} from "@fdash-app/contracts";
import { describe, expect, it, vi } from "vitest";
import { helperServing } from "./helper-serving.ts";
import type { OfferedFiles } from "./offered-files.ts";

function setup(content: () => ReadableStream<Uint8Array> | undefined) {
  const messages: object[] = [];
  const frames: { kind: number; stream: number; length: number }[] = [];
  const serving = helperServing({
    message: (message) => messages.push(message),
    frame: (kind, stream, payload) => frames.push({ kind, stream, length: payload?.length ?? 0 }),
  });
  let signal: AbortSignal | undefined;
  const files: OfferedFiles = {
    list: async () => [{ segments: ["a"], folder: false, size: 1 }],
    open: async (_item, _from, given) => {
      signal = given;
      return content();
    },
  };
  serving.add(3, files);
  const open = (request: number) =>
    serving.ask({ type: "clipboard.open", offer: 3, request, item: 0, from: 0 });
  const sent = () => frames.reduce((sum, { length }) => sum + length, 0);
  return { serving, messages, frames, open, sent, stopped: () => signal?.aborted };
}

/** A stream of `total` bytes in one piece, which says when it is cancelled; without `ends` it has more to come. */
function bytes(total: number, cancel = vi.fn(), ends = true) {
  let given = false;
  return new ReadableStream<Uint8Array>({
    pull(controller) {
      if (given) return ends ? controller.close() : new Promise<void>(() => undefined);
      given = true;
      controller.enqueue(new Uint8Array(total));
    },
    cancel,
  });
}

describe("what the helper asks for", () => {
  it("gives the list of an offer, and refuses that of an offer it does not have", async () => {
    const { serving, messages } = setup(() => undefined);
    serving.ask({ type: "clipboard.list", offer: 3, request: 1 });
    serving.ask({ type: "clipboard.released", offer: 3 });
    serving.ask({ type: "clipboard.list", offer: 3, request: 2 });
    await vi.waitFor(() => expect(messages).toHaveLength(2));
    expect(messages).toContainEqual({
      type: "clipboard.listed",
      request: 1,
      items: [{ segments: ["a"], folder: false, size: 1 }],
    });
    expect(messages).toContainEqual({ type: "clipboard.refused", request: 2 });
  });

  it("sends no more than the credit allows, in frames of the link", async () => {
    const total = LINK_WINDOW_BYTES + 5;
    const { serving, frames, open, sent } = setup(() => bytes(total));
    open(7);
    await vi.waitFor(() => expect(sent()).toBe(LINK_WINDOW_BYTES));
    expect(Math.max(...frames.map(({ length }) => length))).toBe(MAX_LINK_DATA_BYTES);
    serving.credit(7, 100);
    await vi.waitFor(() => expect(frames.at(-1)).toEqual({ kind: LINK_END, stream: 7, length: 0 }));
    expect(sent()).toBe(total);
  });

  it("reads no more of a stream that is stopped", async () => {
    const cancel = vi.fn();
    const { serving, frames, open, sent, stopped } = setup(() => bytes(LINK_WINDOW_BYTES + 5, cancel, false));
    open(7);
    await vi.waitFor(() => expect(sent()).toBe(LINK_WINDOW_BYTES));
    serving.ask({ type: "clipboard.stop", request: 7 });
    await vi.waitFor(() => expect(cancel).toHaveBeenCalled());
    expect(stopped()).toBe(true);
    expect(frames.every(({ kind }) => kind === LINK_DATA)).toBe(true);
  });

  it("aborts a stream that cannot be read to its end", async () => {
    const failing = () =>
      new ReadableStream<Uint8Array>({ pull: (controller) => controller.error(new Error("gone")) });
    for (const content of [failing, () => undefined]) {
      const { frames, open } = setup(content);
      open(7);
      await vi.waitFor(() => expect(frames).toEqual([{ kind: LINK_ABORT, stream: 7, length: 0 }]));
    }
  });
});
