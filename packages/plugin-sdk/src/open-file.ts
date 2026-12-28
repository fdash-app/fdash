import type { PluginModule, pluginRuntime, ScreenTextSource } from "@fdash-app/contracts";
import { pluginError } from "./plugin-error.ts";
import { readIn } from "./streams.ts";

type Host = Parameters<PluginModule["create"]>[0];

/** What a parser of a file format needs: the size, and any bytes. */
export interface FileReader {
  /** Absent when it is not known, which is not the same as an empty file. */
  readonly size?: number | undefined;
  /** Up to `length` bytes from `offset`; fewer only at the end of the file. For parts that fit into memory. */
  read(offset: number, length: number): Promise<Uint8Array>;
}

/**
 * A file that plugin code reads, the same in tasks, operations, archives and renditions (plugin API 0.6.3). fdash
 * reads it; the plugin never gets an OS path.
 */
export interface OpenFile extends FileReader {
  readonly name: pluginRuntime.PathSegment;
  /** The bytes one after another, all or from `offset` and at most `length`. For a whole file, however large. */
  stream(range?: { readonly offset?: number; readonly length?: number }): AsyncIterable<Uint8Array>;
}

/** The file of an archive or a rendition, whose size fdash always tells. */
export interface GivenFile extends OpenFile {
  readonly size: number;
}

export interface ReadText {
  readonly encoding: pluginRuntime.TextEncoding;
  readonly utf8: AsyncIterable<Uint8Array>;
}

/** The ways to read a file. */
export interface FileReads {
  readonly bytes: (offset?: number, length?: number) => Promise<AsyncIterable<Uint8Array>>;
  /** For `openText`; without an encoding fdash finds it out. */
  readonly text: (encoding?: pluginRuntime.TextEncoding) => Promise<ReadText>;
}

const TEXTS = new WeakMap<OpenFile, FileReads["text"]>();
const SOURCES = new WeakMap<OpenFile, () => ScreenTextSource>();

export async function textBytesOf(file: OpenFile, encoding?: pluginRuntime.TextEncoding): Promise<ReadText> {
  const text = TEXTS.get(file);
  if (text === undefined) throw pluginError("invalidInput", "openText takes a file that fdash opened");
  return text(encoding);
}

/** How the user interface reads the file by itself; only files of screens have that. */
export const sourceOf = (file: OpenFile) => SOURCES.get(file);

/** `file`, which `openText` takes with this way to its text, and `textView` when there is a `source`. */
export function withText<File extends OpenFile>(
  file: File,
  text: FileReads["text"],
  source?: () => ScreenTextSource,
): File {
  TEXTS.set(file, text);
  if (source !== undefined) SOURCES.set(file, source);
  return file;
}

/** How the call `call` reads the file `file`. */
export const readsOf = (host: Host, call: number, file: pluginRuntime.FileRef): FileReads => ({
  bytes: async (offset, length) => readIn(host, await host.files.readFile(call, file, offset, length)),
  async text(chosen) {
    const { encoding, utf8 } = await host.files.readText(call, file, chosen);
    return { encoding, utf8: readIn(host, utf8) };
  },
});

/** The file that `reads` reads. Opening asks fdash nothing. */
export function openFile<Told extends Pick<OpenFile, "name" | "size">>(
  reads: FileReads,
  told: Told,
): OpenFile & Told {
  const opened: OpenFile & Told = {
    ...told,
    async read(offset, length) {
      const chunks: Uint8Array[] = [];
      for await (const chunk of await reads.bytes(offset, length)) chunks.push(chunk);
      return joined(chunks);
    },
    async *stream({ offset, length } = {}) {
      yield* await reads.bytes(offset, length);
    },
  };
  return withText(opened, reads.text);
}

/** One buffer; a single chunk is handed on as it is. */
function joined(chunks: readonly Uint8Array[]): Uint8Array {
  if (chunks.length === 1 && chunks[0] !== undefined) return chunks[0];
  const bytes = new Uint8Array(chunks.reduce((total, chunk) => total + chunk.length, 0));
  let at = 0;
  for (const chunk of chunks) {
    bytes.set(chunk, at);
    at += chunk.length;
  }
  return bytes;
}
