import {
  checkViewState,
  type EntryDto,
  ScreenFileSchema,
  type VfsPathDto,
  VfsPathSchema,
  type ViewState,
} from "@fdash-app/contracts";
import { isRecord } from "../../workspace/is-record.ts";
import { decodePlace } from "../stored-place.ts";
import type { KindTab, TabDataCodec, TabKind } from "../tab-kind.ts";

/** A file or folder handed to a page when it was opened. */
export interface PageFile {
  readonly path: VfsPathDto;
  readonly displayName: string;
  readonly kind: EntryDto["kind"];
}

/** Where a view of a text in a described screen was left. */
export interface TextPlace {
  readonly view: number;
  /** The file; `null` for a text of the plugin's own. */
  readonly path: VfsPathDto | null;
  readonly byte: number;
}

function textPlaces(raw: unknown): readonly TextPlace[] {
  if (!Array.isArray(raw)) return [];
  return raw.filter(isRecord).flatMap(({ view, path, byte }) => {
    const read = VfsPathSchema.nullable().safeParse(path);
    const areNumbers = Number.isSafeInteger(view) && Number.isSafeInteger(byte);
    return areNumbers && read.success ? [{ view: Number(view), path: read.data, byte: Number(byte) }] : [];
  });
}

/** What the tab of a plugin's page knows. */
export interface PageData {
  /** The page's id (`shelve.list`), without a version: an updated plugin opens it with its new page. */
  readonly pageId: string;
  /** The page's title when it was opened: the tab has its name before the plugins are known. */
  readonly title: string;
  /** The folder it was opened in. */
  readonly folder: VfsPathDto;
  /**
   * What was marked when it was opened. `null` once the page saved a state, which stands for them from
   * then on, and after a restart: they may be thousands, so they are never stored.
   */
  readonly files: readonly PageFile[] | null;
  /** The id of the tab it was opened from; that tab may be gone. */
  readonly opener: string | null;
  /** What the page saved to be where it was when it is loaded again; `null`: nothing. */
  readonly state: ViewState;
  /** Where the user is in the texts of a described screen. */
  readonly texts?: readonly TextPlace[];
}

const PAGE_CODEC: TabDataCodec<PageData> = {
  version: 1,
  encode: ({ pageId, title, folder, opener, state, texts }, placeOf) => ({
    pageId,
    title,
    folder,
    opener: opener === null ? null : placeOf(opener),
    state,
    ...(texts === undefined ? {} : { texts }),
  }),
  decode: (version, raw, { tabAt }) => {
    if (version !== PAGE_CODEC.version || !isRecord(raw)) return undefined;
    const folder = VfsPathSchema.safeParse(raw.folder);
    if (typeof raw.pageId !== "string" || typeof raw.title !== "string" || !folder.success) return undefined;
    const place = decodePlace(raw.opener);
    const state = checkViewState(raw.state);
    const texts = textPlaces(raw.texts);
    return {
      pageId: raw.pageId,
      title: raw.title,
      folder: folder.data,
      files: null,
      opener: place === undefined ? null : (tabAt(place) ?? null),
      state: state.ok ? state.state : null,
      ...(texts.length === 0 ? {} : { texts }),
    };
  },
};

const FilesSchema = ScreenFileSchema.array().nullable();

/** A tab that shows a page of a plugin's own (ADR-0038). */
export const PAGE_KIND: TabKind<PageData> = {
  id: "page",
  inTabSets: false,
  codec: PAGE_CODEC,
  namePath: ({ title }) => [title],
  icon: () => "plugin",
  folder: ({ folder }) => folder,
  // A page reads no files, so nothing has to stay open for it.
  openPaths: () => [],
  openedFromTab: true,
  opener: ({ opener }) => opener,
  leaveCommand: "page.back",
  detached: {
    merge: ({ opener }, reported) => ({ ...reported, opener }),
    // The other window opens the page as this one would: until it has saved a state, with its files.
    extra: {
      encode: ({ files }) => ({ files }),
      decode: (data, { files }) => ({ ...data, files: FilesSchema.safeParse(files).data ?? null }),
    },
  },
  // Escape is the page's: it closes the page's own details and dialogs.
  keys: () => new Map(),
  // The state may name what only one page may write to (a session), so a copy starts without it.
  copy: ({ texts: _, ...data }) => ({ ...data, state: null }),
};

export function withPage(data: PageData): KindTab {
  return { kindId: PAGE_KIND.id, kindData: data };
}

/** What the tab of a plugin's page knows; `undefined` for a tab of another kind. */
export function pageData(tab: KindTab): PageData | undefined {
  return tab.kindId === PAGE_KIND.id ? (tab.kindData as PageData) : undefined;
}
