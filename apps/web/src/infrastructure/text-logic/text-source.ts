/**
 * Reads what the shared text logic asks of the core: ranges of the file, and scans of all of it (ADR-0051). What an answer
 * means is the logic's business; here its bytes are only handed on.
 */

import { formatPathText, type TextAskDto, type TextToldDto, type VfsPathDto } from "@fdash-app/contracts";
import type { CoreClient } from "@fdash-app/web-core";

const PART_TIMEOUT_MS = 30_000;

type Read = Extract<TextAskDto, { ask: "read" }>;

export interface TextSourceOptions {
  readonly client: CoreClient;
  readonly pluginId: string;
  readonly path: VfsPathDto;
  readonly tell: (told: TextToldDto) => void;
  /** Some more bytes of the answer to a question. */
  readonly take: (id: number, bytes: Uint8Array) => void;
}

const messageOf = (error: unknown) => (error instanceof Error ? error.message : String(error));

export class TextSource {
  readonly #options: TextSourceOptions;
  readonly #running = new Map<number, AbortController>();
  #isEnded = false;

  constructor(options: TextSourceOptions) {
    this.#options = options;
  }

  /** Nobody waits for any answer any more. */
  end(): void {
    this.#isEnded = true;
    for (const id of this.#running.keys()) this.cancel(id);
  }

  cancel(id: number): void {
    this.#running.get(id)?.abort();
    this.#running.delete(id);
  }

  async token(): Promise<void> {
    const { client, pluginId, path, tell } = this.#options;
    const granted = await client.pluginTextUrl(pluginId, formatPathText(path));
    if (this.#isEnded) return;
    if (!granted.ok) tell({ tell: "noToken", message: granted.error.message });
    else {
      const { url, expiresInSeconds } = granted.value;
      const token = new URLSearchParams(url.slice(url.indexOf("?"))).get("token") ?? "";
      tell({ tell: "token", token, seconds: expiresInSeconds });
    }
  }

  async read({ id, path, query, range }: Read): Promise<void> {
    const { client, tell } = this.#options;
    const running = new AbortController();
    this.#running.set(id, running);
    // A scan of a large file takes as long as it takes.
    const signals = range === null ? [] : [AbortSignal.timeout(PART_TIMEOUT_MS)];
    let told: TextToldDto = { tell: "answered", id };
    try {
      const response = await fetch(client.streamUrl(path, query), {
        ...(range === null ? {} : { headers: { Range: range } }),
        cache: "no-store",
        signal: AbortSignal.any([running.signal, ...signals]),
      });
      const { status, headers } = response;
      const [contentRange, lastModified] = [headers.get("content-range"), headers.get("last-modified")];
      const head = { tell: "answer", id, status, contentRange, lastModified } as const;
      await this.#handOn(response, head, running.signal);
    } catch (error) {
      told = { tell: "notAnswered", id, message: messageOf(error) };
    }
    this.#running.delete(id);
    if (!running.signal.aborted) tell(told);
  }

  async #handOn(response: Response, head: TextToldDto & { id: number }, signal: AbortSignal): Promise<void> {
    const { tell, take } = this.#options;
    // A part of the file is of no use until all of it is here.
    const whole =
      head.tell === "answer" && head.contentRange !== null ? await response.arrayBuffer() : undefined;
    if (signal.aborted) return;
    tell(head);
    if (whole !== undefined) return take(head.id, new Uint8Array(whole));
    const reader = response.body?.getReader();
    for (;;) {
      const next = await reader?.read();
      if (next?.value === undefined || signal.aborted) return;
      take(head.id, next.value);
    }
  }
}
