import type { Readable, Writable } from "node:stream";
import {
  type ClipboardLinkAppMessage,
  type ClipboardLinkHelperMessage,
  ClipboardLinkHelperMessageSchema,
  LINK_MESSAGE,
  LinkFrameDecoder,
  LinkFrameEncoder,
} from "@fdash-app/contracts";
import type { ClipboardFailure, SystemClipboard } from "./system-clipboard.ts";

/** A helper longer at one question than this is stopped. */
export const CLIPBOARD_TIMEOUT_MS = 10_000;

/** The helper's process, as far as it is used; a `ChildProcess` with pipes is one. */
export interface HelperProcess {
  readonly stdin: Writable;
  readonly stdout: Readable;
  once(event: "exit" | "error", listener: () => void): unknown;
  kill(signal: "SIGKILL"): unknown;
}

export interface HelperClipboardDeps {
  readonly start: () => HelperProcess;
  /** Told without any path or name. */
  readonly onProblem: (problem: string) => void;
}

/** A question without the id that the link gives it. */
type Question = ClipboardLinkAppMessage extends infer Message
  ? Message extends { id: number }
    ? Omit<Message, "id">
    : never
  : never;

interface Helper {
  ask(question: Question): Promise<ClipboardLinkHelperMessage | undefined>;
  end(): void;
  readonly alive: boolean;
}

/** One running helper: questions go one at a time, so there is one waiting answer at most. */
function helperOn(child: HelperProcess, onProblem: (problem: string) => void): Helper {
  const encoder = new LinkFrameEncoder();
  let alive = true;
  let nextId = 0;
  let waiting: { id: number; answer: (message: ClipboardLinkHelperMessage | undefined) => void } | undefined;
  let parts: Uint8Array[] = [];
  const stop = (problem?: string): void => {
    if (!alive) return;
    alive = false;
    if (problem !== undefined) onProblem(problem);
    child.kill("SIGKILL");
    waiting?.answer(undefined);
  };
  const received = (bytes: Uint8Array): void => {
    let json: unknown;
    try {
      json = JSON.parse(Buffer.from(bytes).toString("utf8"));
    } catch {
      json = undefined;
    }
    const parsed = ClipboardLinkHelperMessageSchema.safeParse(json);
    if (parsed.success && "id" in parsed.data && parsed.data.id === waiting?.id) waiting.answer(parsed.data);
    else stop("The clipboard helper answered wrongly");
  };
  const unexpected = (): void => stop("The clipboard helper sent what is no answer");
  const decoder = new LinkFrameDecoder({
    message: (bytes, last) => {
      parts.push(bytes.slice());
      if (!last) return;
      const whole = Buffer.concat(parts);
      parts = [];
      received(whole);
    },
    data: unexpected,
    end: unexpected,
    abort: unexpected,
    credit: unexpected,
    close: () => stop("The clipboard helper closed the link"),
    invalid: unexpected,
  });
  child.stdout.on("data", (chunk: Buffer) => decoder.push(chunk));
  child.once("exit", () => stop("The clipboard helper ended"));
  child.once("error", () => stop("The clipboard helper cannot be run"));
  child.stdin.on("error", () => stop("The clipboard helper takes no questions"));

  return {
    get alive() {
      return alive;
    },
    ask(question) {
      if (!alive) return Promise.resolve(undefined);
      nextId += 1;
      const id = nextId;
      return new Promise((resolve) => {
        const timer = setTimeout(
          () => stop("The clipboard helper did not answer in time"),
          CLIPBOARD_TIMEOUT_MS,
        );
        const answer = (message: ClipboardLinkHelperMessage | undefined): void => {
          waiting = undefined;
          clearTimeout(timer);
          resolve(message);
        };
        waiting = { id, answer };
        const bytes = Buffer.from(JSON.stringify({ ...question, id }), "utf8");
        child.stdin.write(encoder.header(LINK_MESSAGE, 0, bytes.length));
        child.stdin.write(bytes);
      });
    },
    end() {
      // It ends with its input.
      alive = false;
      child.stdin.end();
    },
  };
}

/**
 * The clipboard of Windows through the helper `fdash-clipboard` (ADR-0063): a process started at the first use and
 * kept. One that hangs or dies is killed, the question answers `failed` and the next one starts another.
 */
export function helperClipboard({ start, onProblem }: HelperClipboardDeps): SystemClipboard {
  let helper: Helper | undefined;
  let last: Promise<unknown> = Promise.resolve();

  const startHelper = (): Helper | undefined => {
    try {
      return helperOn(start(), onProblem);
    } catch {
      onProblem("The clipboard helper cannot be started");
      return undefined;
    }
  };

  const ask = (question: Question): Promise<ClipboardLinkHelperMessage | undefined> => {
    const answer = last.then(() => {
      if (helper?.alive !== true) helper = startHelper();
      return helper?.ask(question);
    });
    last = answer;
    return answer;
  };

  const failure = (message: ClipboardLinkHelperMessage | undefined): ClipboardFailure =>
    message?.type === "clipboard.failed" ? message.reason : "failed";

  return {
    async write({ mode, record, paths }) {
      const answer = await ask({ type: "clipboard.write", mode, record, paths: [...paths] });
      return answer?.type === "clipboard.written" ? undefined : failure(answer);
    },
    async read() {
      const answer = await ask({ type: "clipboard.read" });
      if (answer?.type !== "clipboard.content") return { ok: false, reason: failure(answer) };
      const { mode, paths, record, token } = answer;
      return { ok: true, files: { mode, paths, ...(record === undefined ? {} : { record }) }, token };
    },
    async clear(token) {
      const answer = await ask({ type: "clipboard.clear", token });
      return answer?.type === "clipboard.cleared" ? undefined : failure(answer);
    },
    dispose() {
      helper?.end();
      helper = undefined;
    },
  };
}
