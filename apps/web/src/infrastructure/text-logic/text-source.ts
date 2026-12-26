/** What the shared text logic asks of the core: ranges of the file, and scans of all of it (ADR-0051). */

import {
  type ErrorBody,
  ErrorBodySchema,
  encodeQuery,
  formatPathText,
  TextLinesItemSchema,
  TextMatchesItemSchema,
  type VfsPathDto,
} from "@fdash-app/contracts";
import type { CoreClient } from "@fdash-app/web-core";
import { jsonLines } from "../json-lines.ts";
import type { TextLogic } from "./text-logic.ts";
import type { TextAsk } from "./text-view.ts";

const PART_TIMEOUT_MS = 30_000;

type Scan = Extract<TextAsk, { ask: "scan" }>;
type Range = Extract<TextAsk, { ask: "range" }>;

class ScanError extends Error {
  readonly body: ErrorBody;

  constructor(body: ErrorBody) {
    super(body.message);
    this.body = body;
  }
}

const messageOf = (error: unknown) => (error instanceof Error ? error.message : String(error));

export class TextSource {
  readonly #client: CoreClient;
  readonly #pluginId: string;
  readonly #path: string;
  readonly #logic: TextLogic;
  readonly #answered: () => void;
  readonly #running = new Map<number, AbortController>();
  readonly #ended = new AbortController();

  /** `answered` is called after each answer the logic took. */
  constructor(options: {
    readonly client: CoreClient;
    readonly pluginId: string;
    readonly path: VfsPathDto;
    readonly logic: TextLogic;
    readonly answered: () => void;
  }) {
    this.#client = options.client;
    this.#pluginId = options.pluginId;
    this.#path = formatPathText(options.path);
    this.#logic = options.logic;
    this.#answered = options.answered;
  }

  /** Nobody waits for any answer any more. */
  end(): void {
    this.#ended.abort();
    for (const scan of this.#running.values()) scan.abort();
  }

  cancel(scan: number): void {
    this.#running.get(scan)?.abort();
    this.#running.delete(scan);
  }

  async range({ id, from, to }: Range): Promise<void> {
    const signal = AbortSignal.any([this.#ended.signal, AbortSignal.timeout(PART_TIMEOUT_MS)]);
    try {
      const url = this.#client.contentUrl(this.#path, "inline");
      const headers = { Range: `bytes=${String(from)}-${String(to - 1)}` };
      const response = await fetch(url, { headers, cache: "no-store", signal });
      const total = Number(/\/(\d+)$/.exec(response.headers.get("content-range") ?? "")?.[1] ?? Number.NaN);
      const version = response.headers.get("last-modified") ?? "";
      if (response.status === 416) {
        this.#logic.ranged(id, Number.isNaN(total) ? 0 : total, version, new Uint8Array());
      } else if (!response.ok) throw new Error(`HTTP ${String(response.status)}`);
      else {
        const bytes = new Uint8Array(await response.arrayBuffer());
        if (this.#ended.signal.aborted) return;
        // A server without ranges sends the whole file at once.
        if (response.status === 200) this.#logic.ranged(id, bytes.length, version, bytes.subarray(from, to));
        else this.#logic.ranged(id, Number.isNaN(total) ? from + bytes.length : total, version, bytes);
      }
    } catch (error) {
      if (this.#ended.signal.aborted) return;
      this.#logic.rangeFailed(id, messageOf(error));
    }
    this.#answered();
  }

  async token(): Promise<void> {
    const granted = await this.#client.pluginTextUrl(this.#pluginId, this.#path);
    if (this.#ended.signal.aborted) return;
    if (granted.ok) this.#logic.tokenGiven(granted.value.url, granted.value.expiresInSeconds);
    else this.#logic.tokenFailed(granted.error.message);
    this.#answered();
  }

  async scan(asked: Scan): Promise<void> {
    const running = new AbortController();
    this.#running.set(asked.id, running);
    try {
      await this.#read(asked, running.signal);
    } catch (error) {
      if (running.signal.aborted) return;
      const body = error instanceof ScanError ? error.body : undefined;
      const isChanged = (body?.details as { reason?: unknown } | undefined)?.reason === "sourceChanged";
      const why = isChanged ? "changed" : body?.code === "PERMISSION_DENIED" ? "token" : "lasting";
      this.#logic.scanFailed(asked.id, why, messageOf(error));
    }
    this.#running.delete(asked.id);
    if (!running.signal.aborted) this.#answered();
  }

  async #read({ id, token, route, query }: Scan, signal: AbortSignal): Promise<void> {
    const url = `${token.replace("?", `/${route}?`)}&${encodeQuery(query).slice(1)}`;
    const response = await fetch(url, { signal });
    if (!response.ok || response.body === null) {
      const answer = (await response.json().catch(() => undefined)) as { error?: unknown } | undefined;
      const body = ErrorBodySchema.safeParse(answer?.error);
      throw body.success ? new ScanError(body.data) : new Error(`HTTP ${String(response.status)}`);
    }
    const schema = route === "lines" ? TextLinesItemSchema : TextMatchesItemSchema;
    const found: number[] = [];
    let end: (() => void) | undefined;
    for await (const value of jsonLines(response.body)) {
      const item = schema.parse(value);
      if (signal.aborted) return;
      if (item.type === "waiting") this.#progressed(id, "waiting");
      else if (item.type === "progress") this.#progressed(id, item);
      else if (item.type === "error") throw new ScanError(item.error);
      else if (item.type === "line") end = () => this.#logic.foundLine(id, item.line, item.byte, item.lines);
      else if (item.type === "match") found.push(item.byte, item.bytes);
      else if (item.type === "part") found.push(item.byte, item.bytes, item.matches);
      else if (route === "matches") {
        const all = "matches" in item && typeof item.matches === "number" ? item.matches : 0;
        end =
          query.limit === "0"
            ? () => this.#logic.foundCounts(id, all, found)
            : () => this.#logic.foundMatches(id, found);
      }
    }
    if (end === undefined) throw new Error("The scan of the text file was interrupted");
    end();
  }

  #progressed(id: number, progress: { readonly read: number; readonly of: number } | "waiting"): void {
    this.#logic.progressed(id, progress);
    this.#answered();
  }
}
