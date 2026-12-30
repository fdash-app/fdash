/** What a text that is edited needs from outside: its logic, the bytes of its file, and the place that shows it. */
import type {
  ChangedStepDto,
  PlanDto,
  TextEditedDto,
  TextEncodingDto,
  VfsPathDto,
} from "@fdash-app/contracts";
import type { CoreClient } from "../ports/core-client.ts";

/** How the bytes of a text are read. */
export interface Letters {
  readonly encoding: TextEncodingDto;
  /** The letters of the bytes from 0x80 on, of an encoding in which each has one byte. */
  readonly upper?: string | undefined;
}

/** The logic of one editable text (`rust/shared/text-edit`). Places are units of UTF-16. */
export interface EditLogic {
  open(
    file: Letters & {
      readonly bytes: Uint8Array;
      readonly number: number;
      readonly steps: readonly ChangedStepDto[];
    },
  ): TextEditedDto;
  typed(text: string, caret: number, composition?: number): TextEditedDto;
  keepOver(bytes: Uint8Array): TextEditedDto;
  /** The step after which the text had these bytes: `saved`, that of the last save, or the latest one since. */
  stepOf(bytes: Uint8Array, saved: number): number | undefined;
  /** The SHA-256 of the text as it was after a step; empty when that is not known any more. */
  digestAfter(number: number): string;
  tell(
    told:
      | { readonly tell: "undo" | "redo" | "toUtf8" | "oneStep" }
      | { readonly tell: "saved"; readonly number: number }
      | { readonly tell: "replace"; readonly places: number[]; readonly with: string },
  ): TextEditedDto;
  text(): string;
  placeOf(unit: number): { readonly line: number; readonly column: number };
  startOfLine(line: number): number;
  unitAt(byte: number): number;
  byteOf(unit: number): number;
}

/** The file as it is on the disk now. `refused`: the core says why it cannot be read; `away`: the core was not reached. */
export type FileOnDisk =
  | { readonly is: "there"; readonly bytes: Uint8Array }
  | { readonly is: "gone" | "tooLarge" | "away" }
  | { readonly is: "refused"; readonly why: string };

/** Reads bytes for the text. `undefined`: the core was not reached. */
export interface TextFiles {
  /** All of the file; `tooLarge` for one with more bytes than `most`. */
  read(path: VfsPathDto, most: number): Promise<FileOnDisk>;
  /**
   * Whether nothing can be written there, as far as that is known without trying: a place that is only read, or a file that nobody is to
   * write to. A save finds out the rest.
   */
  isReadOnly(path: VfsPathDto): Promise<boolean | undefined>;
  /** What the steps of a kept file begin from, with its digest; `gone` when it is not kept any more. */
  original(id: string): Promise<{ readonly bytes: Uint8Array; readonly sha256: string } | "gone" | undefined>;
  /** How the bytes of a file are to be read when nobody said it. */
  lettersOf(path: VfsPathDto, bytes: Uint8Array): Promise<Letters | undefined>;
  /** The letters of an encoding. */
  lettersIn(path: VfsPathDto, encoding: TextEncodingDto): Promise<Letters | undefined>;
}

type ChangedFilesClient = Pick<
  CoreClient,
  | "listChangedFiles"
  | "keepChangedFile"
  | "getChangedFile"
  | "claimChangedFile"
  | "addChangedSteps"
  | "saveChangedFile"
  | "discardChangedFile"
>;

/** A part of the text, or the cursor when both are the same. */
export interface TextSelection {
  readonly from: number;
  readonly to: number;
}

/** What shows the text now. */
export interface TextStage {
  /** Runs it once no letters are being composed. Whatever changes the text by itself does it in there. */
  whenComposed(act: () => void): void;
  show(text: string, selection: TextSelection): void;
  reveal(selection: TextSelection): void;
}

/** A text that is nowhere but in the page. */
export interface RescuedText {
  readonly text: string;
  /** The digest of the file that it was typed into. */
  readonly saved: string;
}

/** So many letters of a name are in that of a view, whose length has a limit. */
const NAME_LENGTH = 36;
const SEPARATOR = "_";

/** A name for one view of the page. `page`: anything that no other page has, at most 24 letters of it count. */
export const viewOf = (name: string, page: string): string =>
  `${name.slice(0, NAME_LENGTH)}${SEPARATOR}${page.slice(-24)}`;

/** Whether a view had this name in its tab, in this page or in another one. */
export const hasName = (view: string, name: string): boolean =>
  view.startsWith(`${name.slice(0, NAME_LENGTH)}${SEPARATOR}`);

export interface ChangedTextDeps {
  readonly client: ChangedFilesClient;
  readonly logic: EditLogic;
  readonly files: TextFiles;
  readonly path: VfsPathDto;
  /** The plugin on whose screen it is. */
  readonly plugin: string;
  /** Names this view in the core, and no other one: neither in another window nor after the page was loaded again. */
  readonly view: string;
  /** The name that the tab keeps: a view begins with the changes that the one before it with this name left ({@link viewOf}). */
  readonly name: string;
  /** The encoding to read the file in, if somebody chose one. */
  readonly encoding: TextEncodingDto | undefined;
  /** The byte to begin at. */
  readonly byte: number;
  /** What a view before this one could not keep, as its logic broke. */
  readonly rescued?: RescuedText | undefined;
  /** So many bytes of steps the core keeps, if that is not what the contracts say. */
  readonly maxSteps?: number;
  /** Runs something later; the answer prevents it. */
  readonly schedule: (ms: number, run: () => void) => () => void;
  /**
   * Shows the plan of a save that the user has to confirm; `false`: it cannot now. `before`: the last one of this text, which is of no use
   * any more and gives way if it is still shown.
   */
  readonly preview: (plan: PlanDto, before: string | undefined) => boolean;
  /** Something is another way than before. */
  readonly onChange: () => void;
}
