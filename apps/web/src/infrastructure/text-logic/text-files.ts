/** The bytes that a text is edited from, read of the core for a screen of a plugin. */
import {
  ApiErrorSchema,
  formatPathText,
  routes,
  type TextEncodingDto,
  type VfsPathDto,
} from "@fdash-app/contracts";
import type { CoreClient, FileOnDisk, Letters, TextFiles } from "@fdash-app/web-core";

const TIMEOUT_MS = 30_000;

/** What tells the encoding by itself, and is read without the letters of a table. */
const MARKS: readonly (readonly [TextEncodingDto, readonly number[]])[] = [
  ["utf-16le", [0xff, 0xfe]],
  ["utf-16be", [0xfe, 0xff]],
];
const WITHOUT_TABLE: ReadonlySet<TextEncodingDto> = new Set(["utf-8", "utf-16le", "utf-16be"]);

function isUtf8(bytes: Uint8Array): boolean {
  try {
    new TextDecoder("utf-8", { fatal: true }).decode(bytes);
    return true;
  } catch {
    return false;
  }
}

/** All bytes of an answer; `undefined` when they are more than `most`. */
async function bytesOf({ body }: Response, most: number): Promise<Uint8Array | undefined> {
  const reader = body?.getReader();
  const parts: Uint8Array[] = [];
  let size = 0;
  for (;;) {
    const part = (await reader?.read())?.value;
    if (part === undefined) break;
    size += part.length;
    if (size > most) {
      void reader?.cancel();
      return undefined;
    }
    parts.push(part);
  }
  const bytes = new Uint8Array(size);
  let at = 0;
  for (const part of parts) {
    bytes.set(part, at);
    at += part.length;
  }
  return bytes;
}

/** What the core said instead of the bytes; whatever else stands in between says nothing of the file. */
async function refusalOf(response: Response): Promise<FileOnDisk> {
  const said = ApiErrorSchema.safeParse(await response.json().catch(() => undefined));
  if (!said.success) return { is: "away" };
  const { code, message } = said.data.error;
  return code === "NOT_FOUND" ? { is: "gone" } : { is: "refused", why: message };
}

/** The bits of a POSIX mode by which the owner, the group or anybody may write. */
const ANY_MAY_WRITE = 0o222;

type Client = Pick<CoreClient, "streamUrl" | "fileEncoding" | "getRoot" | "stat">;

export class CoreTextFiles implements TextFiles {
  readonly #client: Client;
  readonly #plugin: string;

  /** `plugin`: the one on whose screen the text is. It needs the right to read. */
  constructor(client: Client, plugin: string) {
    this.#client = client;
    this.#plugin = plugin;
  }

  async read(path: VfsPathDto, most: number): Promise<FileOnDisk> {
    const query = { path: formatPathText(path), plugin: this.#plugin };
    try {
      const response = await this.#fetch(routes.content.path, query);
      if (!response.ok) return await refusalOf(response);
      const bytes = await bytesOf(response, most);
      return bytes === undefined ? { is: "tooLarge" } : { is: "there", bytes };
    } catch {
      return { is: "away" };
    }
  }

  async isReadOnly(path: VfsPathDto): Promise<boolean | undefined> {
    const query = { path: formatPathText(path) };
    const [root, entry] = await Promise.all([this.#client.getRoot({ query }), this.#client.stat({ query })]);
    const isAway = [root, entry].some((answer) => !answer.ok && answer.error.kind !== "api");
    if (isAway) return undefined;
    const isRootReadOnly = root.ok && !root.value.capabilities.writable;
    const mode = entry.ok ? entry.value.mode : undefined;
    // A link is not edited in place (ADR-0049): it is opened to be read.
    if (entry.ok && entry.value.kind === "symlink") return true;
    // The core writes to no file that nobody has the right to write to, whoever it runs as.
    return isRootReadOnly || (mode !== undefined && (mode & ANY_MAY_WRITE) === 0);
  }

  async original(id: string) {
    try {
      const response = await this.#fetch(routes.changedFileOriginal.path.replace(":id", id), {});
      if (!response.ok) return (await refusalOf(response)).is === "gone" ? "gone" : undefined;
      const bytes = await bytesOf(response, Number.POSITIVE_INFINITY);
      const sha256 = response.headers.get("etag")?.replaceAll('"', "") ?? "";
      return bytes === undefined ? undefined : { bytes, sha256 };
    } catch {
      return undefined;
    }
  }

  async lettersOf(path: VfsPathDto, bytes: Uint8Array): Promise<Letters | undefined> {
    const marked = MARKS.find(([, mark]) => mark.every((byte, at) => bytes[at] === byte));
    if (marked !== undefined) return { encoding: marked[0] };
    return isUtf8(bytes) ? { encoding: "utf-8" } : this.#ask(path, {});
  }

  async lettersIn(path: VfsPathDto, encoding: TextEncodingDto): Promise<Letters | undefined> {
    return WITHOUT_TABLE.has(encoding) ? { encoding } : this.#ask(path, { encoding });
  }

  async #ask(path: VfsPathDto, asked: { encoding?: TextEncodingDto }): Promise<Letters | undefined> {
    const query = { path: formatPathText(path), plugin: this.#plugin, ...asked };
    const answer = await this.#client.fileEncoding({ query });
    return answer.ok ? answer.value : undefined;
  }

  #fetch(path: string, query: Readonly<Record<string, string>>): Promise<Response> {
    return fetch(this.#client.streamUrl(path, query), {
      cache: "no-store",
      signal: AbortSignal.timeout(TIMEOUT_MS),
    });
  }
}
