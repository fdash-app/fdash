import {
  checkViewState,
  formatSegmentDisplay,
  type VfsPathDto,
  VfsPathSchema,
  type ViewState,
} from "@fdash-app/contracts";
import { FOCUS_CHORDS } from "../../keymap/chord.ts";
import { crumbsOf } from "../../navigation/crumbs.ts";
import { fileTypeTable, resolveFileType } from "../../plugins/file-types.ts";
import { isRecord } from "../../workspace/is-record.ts";
import { pluginOfId } from "../plugin-of-id.ts";
import { decodePlace } from "../stored-place.ts";
import { decodeTextPlaces, type TextPlace, withoutViews } from "../stored-text-places.ts";
import type { KindTab, TabDataCodec, TabKind } from "../tab-kind.ts";

/** What a viewer's tab knows. */
export interface ViewerData {
  /** The viewer's id (`text-viewer.text`), without a version: an updated plugin opens it with its new page. */
  readonly viewerId: string;
  /** The file shown now; a page that steps through its folder changes it. */
  readonly path: VfsPathDto;
  /** The id of the tab it was opened from, to go back to; that tab may be gone. */
  readonly opener: string | null;
  /**
   * Where the user is in the file, as the viewer's page saved it; `null`: nothing saved. It belongs to
   * this viewer and this file, so a change of either drops it (`viewer-tabs.ts`).
   */
  readonly state: ViewState;
  /** Where the user is in the texts of a described screen, in each file by itself. */
  readonly texts?: readonly TextPlace[];
  /**
   * The viewer goes by the name of the file alone so far, as its content is still asked for (`OpenedByName`): nothing of
   * the file is shown. Stored too, so that a tab from before a reload is asked for again.
   */
  readonly byName?: true;
}

const VIEWER_CODEC: TabDataCodec<ViewerData> = {
  version: 2,
  // Ids are new after a reload, so the opener is stored by its place.
  encode: ({ viewerId, path, opener, state, texts, byName }, placeOf) => ({
    viewerId,
    path,
    opener: opener === null ? null : placeOf(opener),
    state,
    ...(texts === undefined ? {} : { texts }),
    ...(byName === undefined ? {} : { byName }),
  }),
  decode: (version, raw, { tabAt }) => {
    if (version !== VIEWER_CODEC.version || !isRecord(raw)) return undefined;
    const path = VfsPathSchema.safeParse(raw.path);
    if (typeof raw.viewerId !== "string" || !path.success || path.data.segments.length === 0)
      return undefined;
    const place = decodePlace(raw.opener);
    const state = checkViewState(raw.state);
    return {
      viewerId: raw.viewerId,
      path: path.data,
      opener: place === undefined ? null : (tabAt(place) ?? null),
      state: state.ok ? state.state : null,
      ...decodeTextPlaces(raw.texts),
      ...(raw.byName === true ? { byName: true as const } : {}),
    };
  },
};

/** A tab that shows a file in a plugin's viewer (ADR-0038). */
export const VIEWER_KIND: TabKind<ViewerData> = {
  id: "viewer",
  inTabSets: false,
  codec: VIEWER_CODEC,
  namePath: ({ path }, { roots, rootsLabel }) =>
    crumbsOf(path, roots, rootsLabel)
      .slice(1)
      .map((crumb) => crumb.label),
  icon: () => "file",
  iconSvg: (data, plugins) => resolveFileType(viewedName(data), fileTypeTable(plugins))?.iconSvg,
  plugin: ({ viewerId }) => pluginOfId(viewerId),
  folder: ({ path }) => ({ ...path, segments: path.segments.slice(0, -1) }),
  openPaths: ({ path }) => [path],
  openedFromTab: true,
  opener: ({ opener }) => opener,
  leaveCommand: "viewer.close",
  // Its window could not ask again, nor put another viewer in place of a wrong one.
  detached: { isFree: isSure, merge: ({ opener }, reported) => ({ ...reported, opener }) },
  // Escape closes. View and Edit are the same commands as in a list: of the one that is shown, its key goes back and
  // leaves the tab open (plan 3.3), the other one takes its place (ADR-0061, decision 6). Tab switches panels as in a
  // list (owner decision 2026-12-25), where the user's keys for that have it; other keys for it a page hands back anyway.
  keys: (chordsOf) =>
    new Map([
      ...chordsOf("panel.focusOther")
        .filter((chord) => FOCUS_CHORDS.has(chord))
        .map((chord) => [chord, "panel.focusOther"] as const),
      // Only the keys that run them there: one that the user gave to another command stays that command's.
      ...["entry.view", "entry.edit"].flatMap((id) => chordsOf(id).map((chord) => [chord, id] as const)),
      ["Escape", "viewer.close"],
    ]),
  copy: ({ texts, ...data }) => ({ ...data, ...(texts === undefined ? {} : { texts: withoutViews(texts) }) }),
};

export function withViewer(data: ViewerData): KindTab {
  return { kindId: VIEWER_KIND.id, kindData: data };
}

/** What a viewer's tab knows; `undefined` for a tab of another kind. */
export function viewerData(tab: KindTab): ViewerData | undefined {
  return tab.kindId === VIEWER_KIND.id ? (tab.kindData as ViewerData) : undefined;
}

/** Whether a viewer is known to be right for its file; until then nothing of the file is shown. */
function isSure({ byName }: Pick<ViewerData, "byName">): boolean {
  return byName === undefined;
}

/** The same of any tab: one of another kind is what it is. */
export function isSureTab(tab: KindTab): boolean {
  const data = viewerData(tab);
  return data === undefined || isSure(data);
}

/** The name of the file a viewer shows. */
export function viewedName({ path }: Pick<ViewerData, "path">): string {
  const last = path.segments.at(-1);
  return last === undefined ? "" : formatSegmentDisplay(last);
}
