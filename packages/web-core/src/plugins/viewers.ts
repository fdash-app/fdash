import {
  FRAME_CALL_CAPABILITIES,
  type PluginDto,
  type PluginPageDto,
  type PluginViewerDto,
} from "@fdash-app/contracts";
import { DEFAULT_INPUT, type InputMode, needsTouchLayout } from "../layout/layout-policy.ts";
import {
  lastExtension,
  MATCH_RANK,
  matchedExtension,
  mimeRank,
  mimeTypeOf,
  nameEnding,
} from "./file-match.ts";
import { decideFileType, type FileTypeTable, resolveFileType } from "./file-types.ts";

/**
 * What opens a file: the viewers (F3) or the editors (F4, ADR-0061) of the plugins. One rule finds and ranks both, each
 * with the user's "Always use" choices of its own.
 */
export type OpenerKind = "viewers" | "editors";

/** The user setting that holds the choices for each. */
export const CHOICES_SETTING = { viewers: "defaultViewers", editors: "defaultEditors" } as const;

/** Both lists of a plugin: an id is in one of them. */
const openersOf = ({ viewers = [], editors = [] }: PluginDto) => [...viewers, ...editors];

/** A viewer that opens a file (brief 8.7): it shows it in a page, or in a described screen. */
export interface ViewerOption {
  /** Its id (`text-viewer.text`). */
  readonly id: string;
  readonly title: string;
  readonly pluginId: string;
  readonly page?: PageOption;
  readonly screen?: ScreenOption;
  /** What of the file is read at once, for a screen that shows it. */
  readonly reads?: "text";
}

/** A page of a viewer, or of a plugin's own (`pageById`), as the frame layer needs it. */
export interface PageOption {
  /** The id of its viewer, or its own. */
  readonly id: string;
  readonly title: string;
  readonly pluginId: string;
  readonly pluginVersion: string;
  /** Its page, relative to the plugin folder; loaded through `CoreClient.pluginAssetUrl`. */
  readonly page: string;
  /** Its plugin may read files (`permissions.fs: "read"`): the frame's file calls are allowed. */
  readonly readsFiles: boolean;
  /**
   * Its plugin uses `frame.renditions` (ADR-0034, viewer use): fdash asks for the shown file's
   * rendition while the page loads.
   */
  readonly renditions: boolean;
  /** Its plugin uses `frame.viewer.neighbours`: the page hears when the files around the shown one change. */
  readonly neighbours: boolean;
  /** Its plugin uses `frame.settings`: fdash reads the plugin's settings for the page while it loads. */
  readonly settings: boolean;
  /** Its plugin uses `frame.drop`: files dragged from a list can be dropped on its page in a tab. */
  readonly takesFiles: boolean;
  /** Its plugin uses `frame.tasks`: the page starts its tasks and hears of its jobs. */
  readonly tasks: boolean;
  /** The names of its shortcuts, whose keys the page is told. */
  readonly shortcuts: readonly string[];
}

/** The viewers that open a file, the default first, and the extension "Always use" applies to. */
export interface ViewerMatches {
  readonly viewers: readonly ViewerOption[];
  /** The file's extension (`.txt`), or "" when it has none (then nothing can be remembered). */
  readonly extension: string;
  /** The user chose the first viewer for this extension ("Always use for .ext"). */
  readonly chosen: boolean;
}

export interface ViewerQuery {
  /** Which of the two; absent: the viewers. */
  readonly of?: OpenerKind;
  /** The file's display name. */
  readonly name: string;
  /** `coarse` leaves out pages that do not support touch layouts (`mobile: false`). */
  readonly input: InputMode;
  readonly fileTypes: FileTypeTable;
  /** The user's choices: extension (`.log`) to viewer id (the user setting of {@link CHOICES_SETTING}). */
  readonly choices: Readonly<Record<string, string>>;
  /**
   * The file's type by its content, once the probe answered (ADR-0034); it replaces the type by
   * extension, and a viewer declaring file types without it no longer matches by extension (a
   * `.ts` that is a video leaves the text viewer), nor does any viewer without it when the content
   * contradicts the name (a PNG named `.log` leaves the log viewer; MIME types, taken from the
   * name, then do not count either). A viewer declaring no types opens the content's type when
   * one of its extensions belongs to that type alone. Absent: by extension.
   */
  readonly contentType?: string;
}

/** `undefined` for one that names a screen its plugin does not have. */
function viewerOption(plugin: PluginDto, viewer: PluginViewerDto): ViewerOption | undefined {
  const { id, title, page, reads } = viewer;
  const known = { id, title, pluginId: plugin.id };
  if (page !== undefined) return { ...known, page: pageOption(plugin, { ...viewer, page }) };
  const screen = plugin.screens?.find((each) => each.id === viewer.screen);
  if (screen === undefined) return undefined;
  return { ...known, screen: screenOption(plugin, screen), ...(reads === undefined ? {} : { reads }) };
}

function pageOption(plugin: PluginDto, viewer: PluginPageDto): PageOption {
  return {
    id: viewer.id,
    title: viewer.title,
    pluginId: plugin.id,
    pluginVersion: plugin.version,
    page: viewer.page,
    readsFiles: plugin.permissions.fs === "read",
    renditions: (plugin.capabilities ?? []).includes(FRAME_CALL_CAPABILITIES["rendition.url"]),
    neighbours: (plugin.capabilities ?? []).includes(FRAME_CALL_CAPABILITIES["viewer.neighbours"]),
    settings: (plugin.capabilities ?? []).includes(FRAME_CALL_CAPABILITIES["settings.get"]),
    takesFiles: (plugin.capabilities ?? []).includes("frame.drop"),
    tasks: (plugin.capabilities ?? []).includes(FRAME_CALL_CAPABILITIES["task.start"]),
    shortcuts: (viewer.shortcuts ?? []).map(({ id }) => id),
  };
}

/** Whether a plugin's page can be used with this input. */
export function fitsInput(viewer: Pick<PluginPageDto, "mobile">, input: InputMode): boolean {
  return viewer.mobile || !needsTouchLayout(input);
}

/**
 * The viewer or editor with an id, for a tab that shows it; `undefined` when its plugin is not there or not
 * enabled, or its page does not support this input (a workspace restored on a phone).
 */
export function viewerById(
  plugins: readonly PluginDto[],
  id: string,
  input: InputMode,
): ViewerOption | undefined {
  return ofEnabled(plugins, (plugin) => {
    const viewer = openersOf(plugin).find((each) => each.id === id);
    return viewer !== undefined && fitsInput(viewer, input) ? viewerOption(plugin, viewer) : undefined;
  });
}

/** Whether an id is that of an editor; one that no enabled plugin has counts as a viewer's. */
export function openerKindOf(plugins: readonly PluginDto[], id: string): OpenerKind {
  const isEditor = plugins.some(
    (plugin) => plugin.status === "enabled" && (plugin.editors ?? []).some((each) => each.id === id),
  );
  return isEditor ? "editors" : "viewers";
}

/** Whether there is an editor at all; without one nothing of editing is offered. */
export function hasEditors(plugins: readonly PluginDto[]): boolean {
  return plugins.some((plugin) => plugin.status === "enabled" && (plugin.editors ?? []).length > 0);
}

/** A described screen of a plugin (ADR-0050), for the tab that shows it. fdash draws it, so it suits every input. */
export interface ScreenOption {
  readonly id: string;
  readonly title: string;
  readonly pluginId: string;
  readonly pluginName: string;
  readonly pluginVersion: string;
}

/** `undefined` when its plugin is not there or not enabled. */
export function screenById(plugins: readonly PluginDto[], id: string): ScreenOption | undefined {
  return ofEnabled(plugins, (plugin) => {
    const screen = plugin.screens?.find((each) => each.id === id);
    return screen === undefined ? undefined : screenOption(plugin, screen);
  });
}

const screenOption = (
  { id: pluginId, name: pluginName, version: pluginVersion }: PluginDto,
  { id, title }: Pick<ScreenOption, "id" | "title">,
): ScreenOption => ({ id, title, pluginId, pluginName, pluginVersion });

/** The page of a plugin's own with an id, for the tab that shows it; as {@link viewerById}. */
export function pageById(
  plugins: readonly PluginDto[],
  id: string,
  input: InputMode,
): PageOption | undefined {
  return ofEnabled(plugins, (plugin) => {
    const page = plugin.pages?.find((each) => each.id === id);
    return page !== undefined && fitsInput(page, input) ? pageOption(plugin, page) : undefined;
  });
}

/** The icon of a page or a screen of a plugin's own: that of the command that opens it, as neither has one itself. */
export function pageIconSvg(plugins: readonly PluginDto[], id: string): string | undefined {
  return ofEnabled(
    plugins,
    ({ commands }) => commands.find(({ page, iconSvg }) => page === id && iconSvg !== undefined)?.iconSvg,
  );
}

/** The first answer of an enabled plugin. */
function ofEnabled<Option>(
  plugins: readonly PluginDto[],
  find: (plugin: PluginDto) => Option | undefined,
): Option | undefined {
  for (const plugin of plugins) {
    const found = plugin.status === "enabled" ? find(plugin) : undefined;
    if (found !== undefined) return found;
  }
  return undefined;
}

/**
 * Every viewer of the enabled plugins that opens a file (owner decision 2026-12-21): matched by
 * extension, MIME type (from the extension) and file type. The default comes first: the user's
 * choice for the extension when that viewer matches, else the most specific match (extension, then
 * MIME type, then file type), on a tie a third-party plugin before a built-in one, then by plugin
 * id and declaration order. F3 opens the first; "Open with…" lists them all.
 */
export function viewersFor(plugins: readonly PluginDto[], query: ViewerQuery): ViewerMatches {
  const { name } = query;
  const mimeType = mimeTypeOf(name);
  const { contentType } = query;
  const decided = decideFileType(name, query.fileTypes, {
    probed: contentType === undefined ? undefined : { state: "known", id: contentType },
  });
  const typeId = decided.pending ? undefined : decided.fileType?.id;
  const byName = resolveFileType(name, query.fileTypes)?.id;
  /**
   * The types a viewer that declares none opens when the content decided the type: those its
   * extensions belong to alone (the image viewer's `.png` is only an image), so a picture with a
   * wrong extension still opens in it.
   */
  const impliedTypes = (extensions: readonly string[]): ReadonlySet<string> =>
    new Set(
      extensions.flatMap((extension) => {
        const ids = new Set(
          query.fileTypes.types.filter((type) => type.extensions.includes(extension)).map((type) => type.id),
        );
        return ids.size === 1 ? [...ids] : [];
      }),
    );
  const ranked = plugins
    .filter((plugin) => plugin.status === "enabled")
    .flatMap((plugin) =>
      (plugin[query.of ?? "viewers"] ?? []).flatMap((viewer, order) => {
        if (!fitsInput(viewer, query.input)) return [];
        // Content of another type rules out an extension match: of a viewer that declares types
        // without it, and of any viewer when the content contradicts the name (a wrong extension).
        const otherType =
          contentType !== undefined &&
          !viewer.fileTypes.includes(contentType) &&
          (viewer.fileTypes.length > 0 || contentType !== byName);
        const opensType =
          typeId !== undefined &&
          (viewer.fileTypes.includes(typeId) ||
            (contentType !== undefined &&
              viewer.fileTypes.length === 0 &&
              impliedTypes(viewer.extensions).has(typeId)));
        const rank =
          !otherType && matchedExtension(name, viewer.extensions) !== undefined
            ? MATCH_RANK.extension
            : Math.max(
                otherType ? 0 : mimeRank(mimeType, viewer.mimeTypes),
                opensType ? MATCH_RANK.fileType : 0,
              );
        const option = rank === 0 ? undefined : viewerOption(plugin, viewer);
        if (option === undefined) return [];
        return [{ option, rank, builtin: plugin.source === "builtin", order }];
      }),
    )
    .sort(
      (a, b) =>
        b.rank - a.rank ||
        Number(a.builtin) - Number(b.builtin) ||
        (a.option.pluginId < b.option.pluginId ? -1 : a.option.pluginId > b.option.pluginId ? 1 : 0) ||
        a.order - b.order,
    )
    .map((entry) => entry.option);
  const extension = lastExtension(name);
  const choice = extension === "" ? undefined : query.choices[extension];
  const chosen = ranked.find((viewer) => viewer.id === choice);
  return {
    viewers: chosen === undefined ? ranked : [chosen, ...ranked.filter((viewer) => viewer !== chosen)],
    extension,
    chosen: chosen !== undefined,
  };
}

/**
 * Whether a viewer that is open opens a file, going by the file's name alone; the rule is that of {@link viewersFor}, asked
 * once for each ending, as a folder may have 100,000 files.
 */
export function opensByName(
  plugins: readonly PluginDto[],
  viewerId: string,
  fileTypes: FileTypeTable,
): (name: string) => boolean {
  const of = openerKindOf(plugins, viewerId);
  const only = plugins.flatMap((plugin) => {
    const chosen = (plugin[of] ?? []).filter((viewer) => viewer.id === viewerId);
    return chosen.length === 0 ? [] : [{ ...plugin, [of]: chosen }];
  });
  const declared = [...only.flatMap(openersOf), ...fileTypes.types].flatMap((each) => each.extensions);
  // A MIME type goes by the last part alone.
  const parts = Math.max(1, ...declared.map((extension) => extension.split(".").length - 1));
  const known = new Map<string, boolean>();
  return (name) => {
    const ending = nameEnding(name, parts);
    const before = known.get(ending);
    if (before !== undefined) return before;
    const query = { of, name, input: DEFAULT_INPUT, fileTypes, choices: {} };
    const opens = viewersFor(only, query).viewers.length > 0;
    known.set(ending, opens);
    return opens;
  };
}
