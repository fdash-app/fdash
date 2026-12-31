import type { Readable, Writable } from "node:stream";
import {
  type ClipboardLinkAppMessage,
  type ClipboardLinkHelperMessage,
  ClipboardLinkHelperMessageSchema,
  LINK_MESSAGE,
  LinkFrameDecoder,
  LinkFrameEncoder,
} from "@fdash-app/contracts";
import { helperServing } from "./helper-serving.ts";
import type { OfferedFiles } from "./offered-files.ts";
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

type Answer = Extract<ClipboardLinkHelperMessage, { id: number }>;

interface Helper {
  /** `files`: what the question offers, asked for under its id from then on. */
  ask(question: Question, files?: OfferedFiles): Promise<Answer | undefined>;
  end(): void;
  readonly alive: boolean;
}

/**
 * One running helper: questions go one at a time, so there is one waiting answer at most. What the helper asks for
 * while somebody pastes is answered beside them.
 */
function helperOn(child: HelperProcess, onProblem: (problem: string) => void): Helper {
  const encoder = new LinkFrameEncoder();
  let alive = true;
  let nextId = 0;
  let waiting: { id: number; answer: (message: Answer | undefined) => void } | undefined;
  let parts: Uint8Array[] = [];
  const frame = (kind: number, stream: number, payload?: Uint8Array): void => {
    if (!alive) return;
    child.stdin.write(encoder.header(kind, stream, payload?.length ?? 0));
    if (payload !== undefined) child.stdin.write(payload);
  };
  const tell = (message: object): void =>
    frame(LINK_MESSAGE, 0, Buffer.from(JSON.stringify(message), "utf8"));
  const serving = helperServing({
    message: (message) => {
      try {
        tell(message);
      } catch {
        // Too long for a frame.
        tell({ type: "clipboard.refused", request: message.request });
      }
    },
    frame,
  });
  const stop = (problem?: string): void => {
    if (!alive) return;
    alive = false;
    if (problem !== undefined) onProblem(problem);
    child.kill("SIGKILL");
    serving.end();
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
    const message = parsed.success ? parsed.data : undefined;
    if (message !== undefined && !("id" in message)) serving.ask(message);
    else if (message !== undefined && message.id === waiting?.id) waiting.answer(message);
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
    credit: (request, bytes) => serving.credit(request, bytes),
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
    ask(question, files) {
      if (!alive) return Promise.resolve(undefined);
      nextId += 1;
      const id = nextId;
      if (files !== undefined) serving.add(id, files);
      return new Promise((resolve) => {
        const timer = setTimeout(
          () => stop("The clipboard helper did not answer in time"),
          CLIPBOARD_TIMEOUT_MS,
        );
        const answer = (message: Answer | undefined): void => {
          waiting = undefined;
          clearTimeout(timer);
          resolve(message);
        };
        waiting = { id, answer };
        tell({ ...question, id });
      });
    },
    end() {
      // It ends with its input, and takes back what it offered.
      alive = false;
      serving.end();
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

  const ask = (question: Question, files?: OfferedFiles): Promise<Answer | undefined> => {
    const answer = last.then(() => {
      if (helper?.alive !== true) helper = startHelper();
      return helper?.ask(question, files);
    });
    last = answer;
    return answer;
  };

  const failure = (message: Answer | undefined): ClipboardFailure =>
    message?.type === "clipboard.failed" ? message.reason : "failed";

  return {
    async write({ mode, record, paths }) {
      const answer = await ask({ type: "clipboard.write", mode, record, paths: [...paths] });
      return answer?.type === "clipboard.written" ? undefined : failure(answer);
    },
    async offer(record, files) {
      const answer = await ask({ type: "clipboard.offer", record }, files);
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
