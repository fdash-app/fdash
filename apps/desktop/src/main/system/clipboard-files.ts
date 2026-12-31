import {
  CLIPBOARD_RECORD_MAX_LENGTH,
  type ClipboardRecord,
  ClipboardRecordSchema,
  type DesktopClipboardAsk,
  DesktopClipboardAskSchema,
  type DesktopClipboardRead,
  type DesktopClipboardWritten,
  type VfsPathDto,
} from "@fdash-app/contracts";
import type { IdentifiedItem, ItemAnswer } from "../core/running-core.ts";
import { offeredFiles } from "./offered-files.ts";
import { plainOsPath } from "./plain-os-path.ts";
import type { SystemClipboard } from "./system-clipboard.ts";

export interface ClipboardFilesDeps {
  readonly clipboard: SystemClipboard;
  /** Where an item is on this machine; `undefined` when no core answers. */
  readonly locate: (path: VfsPathDto) => Promise<ItemAnswer | undefined>;
  /** Which items paths of the system are, one answer each; `undefined` when no core answers. */
  readonly identify: (osPaths: readonly string[]) => Promise<readonly IdentifiedItem[] | undefined>;
  /** Names the run of the core that is running. */
  readonly run: () => string;
  /** A request to the core's API, by which the content of offered files is read. */
  readonly fetch: (request: Request) => Promise<Response>;
}

/** Questions to the core that wait for their answer at once, so that many items take no round trip each. */
const AT_ONCE = 64;

type Ask<Type extends DesktopClipboardAsk["type"]> = Extract<DesktopClipboardAsk, { type: Type }>;
type Answer = DesktopClipboardWritten | DesktopClipboardRead | null;

/**
 * The system's clipboard as the page asks for it (ADR-0063): the main process alone translates between `VfsPath`
 * and paths of the system, and keeps a cut from being pasted twice. Questions are answered one after another, so
 * that the last copy stays in the clipboard.
 */
export function clipboardFiles(deps: ClipboardFilesDeps): (message: unknown) => Promise<Answer> {
  const { clipboard, locate, identify, run, fetch } = deps;
  /** The state of the clipboard whose cut is being pasted, and of the one that was. */
  let pasting: number | undefined;
  let pasted: number | undefined;
  let last: Promise<unknown> = Promise.resolve();

  /** The paths of the system of those `sources` that have one; `undefined` when no core answers. */
  const pathsOf = async (sources: readonly VfsPathDto[]): Promise<string[] | undefined> => {
    const paths: string[] = [];
    for (let from = 0; from < sources.length; from += AT_ONCE) {
      const answers = await Promise.all(
        sources
          .slice(from, from + AT_ONCE)
          // An item in a mounted file has no path of the system: nothing to ask.
          .map((source) => (source.mount === undefined ? locate(source) : Promise.resolve(null))),
      );
      for (const answer of answers) {
        if (answer === undefined) return undefined;
        if (answer?.type === "item.located") paths.push(plainOsPath(answer.osPath));
      }
    }
    return paths;
  };

  /**
   * Puts the items on the clipboard as paths of the system when all of them have one. Otherwise a copy is offered
   * as files that are read when they are pasted, and a cut, which no other program could carry out, is kept for
   * fdash alone: never a part of the items.
   */
  const write = async ({ mode, sources }: Ask<"write">): Promise<DesktopClipboardWritten> => {
    const paths = await pathsOf(sources);
    if (paths === undefined) return { type: "problem", reason: "failed" };
    const at = run();
    const record = JSON.stringify({ run: at, sources } satisfies ClipboardRecord);
    if (record.length > CLIPBOARD_RECORD_MAX_LENGTH) return { type: "problem", reason: "tooLarge" };
    const all = paths.length === sources.length;
    const failure =
      all || mode === "cut"
        ? await clipboard.write({ mode, record, paths: all ? paths : [] })
        : await clipboard.offer(record, offeredFiles(sources, { fetch, current: () => run() === at }));
    if (failure !== undefined) return { type: "problem", reason: failure };
    return { type: "written", onlyHere: all || mode === "copy" ? 0 : sources.length };
  };

  /** The items of a record that this run of fdash wrote. */
  const ownSources = (record: string | undefined): readonly VfsPathDto[] | undefined => {
    if (record === undefined) return undefined;
    let json: unknown;
    try {
      json = JSON.parse(record);
    } catch {
      return undefined;
    }
    const parsed = ClipboardRecordSchema.safeParse(json);
    return parsed.success && parsed.data.run === run() ? parsed.data.sources : undefined;
  };

  /** The items that paths another program put there are, or why none is pasted. */
  const itemsAt = async (
    osPaths: readonly string[],
  ): Promise<readonly VfsPathDto[] | DesktopClipboardRead> => {
    if (osPaths.length === 0) return { type: "nothing", reason: "empty" };
    const items = await identify(osPaths);
    if (items === undefined) return { type: "problem", reason: "failed" };
    const refused = { outside: 0, gone: 0, denied: 0, unsupported: 0, failed: 0 };
    const sources: VfsPathDto[] = [];
    for (const item of items) {
      if (item.type === "found") sources.push(item.path);
      else refused[item.reason] += 1;
    }
    return sources.length === osPaths.length ? sources : { type: "notItems", ...refused };
  };

  const read = async (): Promise<DesktopClipboardRead> => {
    const held = await clipboard.read();
    if (!held.ok) return { type: "problem", reason: held.reason };
    const { files, token } = held;
    const cut = files.mode === "cut";
    // Emptying it may have failed: it is not pasted again all the same.
    if (cut && token === pasted) return { type: "nothing", reason: "empty" };
    if (cut && token === pasting) return { type: "nothing", reason: "pasting" };
    const sources = ownSources(files.record) ?? (await itemsAt(files.paths));
    if ("type" in sources) return sources;
    if (cut) pasting = token;
    return { type: "files", mode: files.mode, sources: [...sources], token };
  };

  const done = async ({ token, accepted }: Ask<"pasted">): Promise<null> => {
    if (token !== pasting) return null;
    pasting = undefined;
    if (!accepted) return null;
    pasted = token;
    await clipboard.clear(token);
    return null;
  };

  const answer = (asked: DesktopClipboardAsk): Promise<Answer> => {
    if (asked.type === "write") return write(asked);
    return asked.type === "read" ? read() : done(asked);
  };

  return (message) => {
    const asked = DesktopClipboardAskSchema.safeParse(message);
    if (!asked.success) return Promise.resolve(null);
    const answered = last.then(() => answer(asked.data));
    last = answered.catch(() => undefined);
    return answered;
  };
}
