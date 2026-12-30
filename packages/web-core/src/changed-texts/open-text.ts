/** Finds what there is of a file that is to be edited: changes that are kept, or the file itself. */
import {
  CHANGED_FILE_MAX_BYTES,
  type ChangedFileDto,
  type ChangedStepDto,
  formatPathText,
} from "@fdash-app/contracts";
import { answered, type Refusal } from "./core-answers.ts";
import type { ChangedTextDeps, Letters } from "./ports.ts";

type Bytes = Letters & { readonly bytes: Uint8Array };

/** A kept file with all that its text is made of. */
export interface KeptText {
  readonly file: ChangedFileDto;
  readonly steps: readonly ChangedStepDto[];
  readonly original: Bytes;
}

type Failed = { readonly refusal: Refusal };

/** A save in between makes another original; it does so only as often as somebody saves. */
const MOST_READS = 5;

export class TextOpener {
  readonly #deps: Pick<ChangedTextDeps, "client" | "files" | "path" | "encoding">;

  constructor(deps: Pick<ChangedTextDeps, "client" | "files" | "path" | "encoding">) {
    this.#deps = deps;
  }

  /** The changes of the file that are kept, and whether a view shows them now. `id`: of a file with another name for the same one. */
  async find(
    id: string | undefined,
  ): Promise<{ readonly file: ChangedFileDto | undefined; readonly isInUse: boolean } | Failed> {
    const { client, path } = this.#deps;
    const listed = await answered(client.listChangedFiles());
    if ("refusal" in listed) return listed;
    const { items, inUse } = listed.value;
    const name = formatPathText(path);
    const file = items.find((item) => item.id === id) ?? items.find((it) => formatPathText(it.path) === name);
    return { file, isInUse: file !== undefined && inUse.includes(file.id) };
  }

  /** Whether the file cannot be changed, as far as that is known; `undefined`: the core was not reached. */
  isReadOnly(): Promise<boolean | undefined> {
    return this.#deps.files.isReadOnly(this.#deps.path);
  }

  /** The steps of a kept file and what they begin from. */
  async load(id: string): Promise<KeptText | Failed> {
    const { client, files, path } = this.#deps;
    for (let read = 0; read < MOST_READS; read++) {
      const original = await files.original(id);
      if (original === undefined) return { refusal: { is: "away" } };
      const content = await answered(client.getChangedFile({ params: { id } }));
      if ("refusal" in content) return content;
      if (original === "gone") return { refusal: { is: "missing" } };
      const { file, steps } = content.value;
      if (original.sha256 !== file.original.sha256) continue;
      // It became one of bytes just now: opening it again tells.
      if (file.encoding === undefined) return { refusal: { is: "missing" } };
      const letters = await files.lettersIn(path, file.encoding);
      if (letters === undefined) return { refusal: { is: "away" } };
      return { file, steps, original: { ...letters, bytes: original.bytes } };
    }
    return { refusal: { is: "away" } };
  }

  /** The file as it is on the disk. */
  async fresh(): Promise<Bytes | "tooLarge" | Failed> {
    const { files, path } = this.#deps;
    const disk = await files.read(path, CHANGED_FILE_MAX_BYTES);
    switch (disk.is) {
      case "there":
        return this.withLetters(disk.bytes);
      case "tooLarge":
        return "tooLarge";
      case "gone":
        return { refusal: { is: "missing" } };
      case "away":
        return { refusal: { is: "away" } };
      case "refused":
        return { refusal: disk };
    }
  }

  async withLetters(bytes: Uint8Array): Promise<Bytes | "tooLarge" | Failed> {
    const { files, path, encoding } = this.#deps;
    if (bytes.length > CHANGED_FILE_MAX_BYTES) return "tooLarge";
    const reading = encoding === undefined ? files.lettersOf(path, bytes) : files.lettersIn(path, encoding);
    const letters = await reading;
    return letters === undefined ? { refusal: { is: "away" } } : { ...letters, bytes };
  }
}
