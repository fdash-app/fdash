/**
 * Reads what the text logic asks of the core: ranges of the file, and scans of all of it (ADR-0051). What an answer
 * means is the logic's business; here its bytes are only handed on.
 */

import {
  formatPathText,
  routes,
  type TextAskDto,
  type TextToldDto,
  type VfsPathDto,
} from "@fdash-app/contracts";
import type { CoreClient } from "@fdash-app/web-core";

const PART_TIMEOUT_MS = 30_000;

type Read = Extract<TextAskDto, { ask: "read" }>;

/** Where the answers to the questions of a text go. */
export interface TextAnswers {
  readonly tell: (told: TextToldDto) => void;
  /** Some more bytes of the answer to a question. */
  readonly take: (id: number, bytes: Uint8Array) => void;
}

/** Answers what the text logic asks for. */
export interface TextReads {
  /** Nobody waits for any answer any more. */
  end(): void;
  cancel(id: number): void;
  token(): Promise<void>;
  read(ask: Read): Promise<void>;
  /** Takes another text, when it is one from memory. */
  set?(text: string): void;
}

type Asked = Pick<Read, "path" | "query">;

/** With what right a file is read. */
export interface TextRights {
  /** The token for the scans with its life in seconds, or why there is none. */
  token(): Promise<{ readonly token: string; readonly seconds: number } | { readonly message: string }>;
  /** The address that is asked; throws why nothing is read any more. */
  asked(ask: Asked): Asked;
}

const messageOf = (error: unknown) => (error instanceof Error ? error.message : String(error));

/** Reads as the viewer of a plugin does: ranges as the user, scans with a token for the file. */
export const viewerRights = (client: CoreClient, pluginId: string, path: VfsPathDto): TextRights => ({
  async token() {
    const granted = await client.pluginTextUrl(pluginId, formatPathText(path));
    if (!granted.ok) return { message: granted.error.message };
    const { url, expiresInSeconds: seconds } = granted.value;
    return { token: new URLSearchParams(url.slice(url.indexOf("?"))).get("token") ?? "", seconds };
  },
  asked: (ask) => ask,
});

/** The scans of a file ask for a token, those for a plugin do not. */
const WITHOUT_TOKEN: Readonly<Record<string, string>> = {
  [routes.textLines.path]: routes.fileLines.path,
  [routes.textMatches.path]: routes.fileMatches.path,
};

/** Reads what fdash draws for a screen of a plugin, which needs the right to read at each request, and no token. */
export const screenRights = (
  pluginId: string,
  path: VfsPathDto,
  /** Why the text is not read any more. */
  refusal: () => string | undefined,
): TextRights => ({
  token: async () => ({ token: "screen", seconds: 3600 }),
  asked: ({ path: address, query: { token: _, ...query } }) => {
    const why = refusal();
    if (why !== undefined) throw new Error(why);
    const file = { ...query, path: formatPathText(path), plugin: pluginId };
    return { path: WITHOUT_TOKEN[address] ?? address, query: file };
  },
});

export interface TextSourceOptions extends TextAnswers {
  readonly client: Pick<CoreClient, "streamUrl">;
  readonly rights: TextRights;
}

export class TextSource implements TextReads {
  readonly #options: TextSourceOptions;
  readonly #running = new Map<number, AbortController>();
  #isEnded = false;

  constructor(options: TextSourceOptions) {
    this.#options = options;
  }

  end(): void {
    this.#isEnded = true;
    for (const id of this.#running.keys()) this.cancel(id);
  }

  cancel(id: number): void {
    this.#running.get(id)?.abort();
    this.#running.delete(id);
  }

  async token(): Promise<void> {
    const { rights, tell } = this.#options;
    const granted = await rights.token();
    if (this.#isEnded) return;
    tell("token" in granted ? { tell: "token", ...granted } : { tell: "noToken", ...granted });
  }

  async read({ id, path, query, range }: Read): Promise<void> {
    const { client, rights, tell } = this.#options;
    const running = new AbortController();
    this.#running.set(id, running);
    // A scan of a large file takes as long as it takes.
    const signals = range === null ? [] : [AbortSignal.timeout(PART_TIMEOUT_MS)];
    let told: TextToldDto = { tell: "answered", id };
    try {
      // As every answer it comes after the question was asked, also when nothing is asked of the core.
      await Promise.resolve();
      const asked = rights.asked({ path, query });
      const response = await fetch(client.streamUrl(asked.path, asked.query), {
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
