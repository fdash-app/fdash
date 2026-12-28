import {
  formatPathText,
  type ScreenElementOf,
  type TextEncodingDto,
  type TextOptionsDto,
  type TextToldDto,
  type VfsPathDto,
} from "@fdash-app/contracts";
import type { CoreClient } from "@fdash-app/web-core";
import type { TextAnswers } from "../../infrastructure/text-logic/text-source.ts";
import type { loadPart } from "../../ui/text-viewer/load-text-part.ts";
import type { OpenText, TextSlot } from "../text-viewer/open-texts.ts";
import type { ViewersView } from "../viewers/viewers-context.ts";

/** The code that is loaded with the first text. */
export type TextPart = Awaited<ReturnType<typeof loadPart>>;

export interface ScreenTextOpening {
  readonly client: CoreClient;
  readonly tabs: ViewersView;
  readonly pluginId: string;
  readonly slot: Required<TextSlot>;
  readonly source: ScreenElementOf<"textView">["source"];
  /** {@link screenTextKey} */
  readonly key: string;
  /** Where it was left. */
  readonly byte: number;
  /** The encoding that was chosen; `null`: the one that the bytes tell. */
  readonly encoding: TextEncodingDto | null;
  readonly options: TextOptionsDto;
  readonly first: readonly TextToldDto[];
  /** Why the file is not read; `undefined` when it is. */
  readonly refusal: string | undefined;
}

export const fileOf = (source: ScreenTextOpening["source"]): VfsPathDto | null =>
  source.from === "file" ? source.path : null;

/**
 * The same for the same text, whoever opens it: the element, or the app ahead of it. `of`: its file, or the number of the opened
 * screen for one of the plugin's own; `round`: another one each time it is opened anew.
 */
export const screenTextKey = (pluginId: string, of: VfsPathDto | number, round: number): string =>
  JSON.stringify([pluginId, typeof of === "number" ? of : formatPathText(of), round]);

/** Opens the text of an element in a described screen, or takes up the one that is open already. */
export function openScreenText(
  code: TextPart,
  { client, tabs, pluginId, slot, source, key, byte, encoding, options, first, refusal }: ScreenTextOpening,
  isAwaited: () => boolean,
): Promise<OpenText | undefined> {
  const path = fileOf(source);
  const reads = (answers: TextAnswers) => {
    if (source.from === "own") return new code.OwnTextSource({ text: source.text, ...answers });
    const rights = code.screenRights(pluginId, source.path);
    const file = new code.TextSource({ client, rights, ...answers });
    file.refuse(refusal);
    return file;
  };
  const file = { path, source: reads, byte, encoding, options, first };
  return code.openText(slot, key, file, tabs, isAwaited);
}
