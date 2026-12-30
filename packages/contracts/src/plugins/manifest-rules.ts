import { checkWhen, formatWhenError } from "../when/when-check.ts";
import type { PluginManifest } from "./manifest.ts";

/**
 * The rules of a manifest that its schema cannot say, because they relate fields to each other. The core has them in
 * `check_manifest.rs`, beside those that need the running fdash (its API versions and capabilities); the vectors in
 * `rust/vectors/manifest-problems.jsonl` hold both to the same answers and texts.
 */

/** How many bytes of a file its content rules may read. */
export const CONTENT_PROBE_BYTES = 8192;

/** What is wrong with a manifest the schema accepts; empty when nothing is. A broken when clause is named alone. */
export function manifestProblems(manifest: PluginManifest): readonly string[] {
  const when = whenProblem(manifest);
  if (when !== undefined) return [when];
  return [
    ...idProblems(manifest),
    ...fileTypeProblems(manifest),
    ...renditionProblems(manifest),
    ...pageProblems(manifest),
    ...downloadProblems(manifest),
    ...entryProblems(manifest),
  ];
}

/** The first when clause with an error, after its field. */
function whenProblem({ contributes }: PluginManifest): string | undefined {
  for (const [index, command] of contributes.commands.entries()) {
    const field = `contributes.commands.${index}`;
    const clauses = [
      { at: `${field}.when`, source: command.when },
      ...command.variants.map(({ when }, at) => ({ at: `${field}.variants.${at}.when`, source: when })),
    ];
    for (const { at, source } of clauses) {
      const checked = source === undefined ? undefined : checkWhen(source);
      if (source !== undefined && checked?.ok === false)
        return `${at}: ${formatWhenError(source, checked.error)}`;
    }
  }
  return undefined;
}

type Contributed<K extends "viewers"> = PluginManifest["contributes"][K][number];

type Kind = readonly [kind: string, items: readonly { readonly id: string }[]];

function idProblems({ id: pluginId, contributes }: PluginManifest): string[] {
  const { commands, columns, forms, reports, viewers, editors = [], pages, screens = [] } = contributes;
  const { fileTypes, vfsProviders, operations } = contributes;
  const qualified = Object.entries({ commands, columns, forms, reports, viewers, editors, pages, screens });
  const prefix = `${pluginId}.`;
  return [
    ...qualified.flatMap(([kind, items]) =>
      items
        .filter(({ id }) => !id.startsWith(prefix))
        .map(({ id }) => `${kind} id '${id}' must start with '${prefix}'`),
    ),
    ...[...qualified, ...Object.entries({ fileTypes, vfsProviders, operations })].flatMap(declaredTwice),
    // A tab holds the id of what shows its file alone, so it names one of the two.
    ...editors
      .filter(({ id }) => viewers.some((viewer) => viewer.id === id))
      .map(({ id }) => `id '${id}' is declared as a viewer and as an editor`),
  ];
}

function declaredTwice([kind, items]: Kind): string[] {
  const seen = new Set<string>();
  return items.flatMap(({ id }) => {
    if (seen.has(id)) return [`${kind} id '${id}' is declared twice`];
    seen.add(id);
    return [];
  });
}

function fileTypeProblems({ contributes: { fileTypes } }: PluginManifest): string[] {
  return [
    ...fileTypes
      .filter(({ extensions, mimeTypes }) => extensions.length === 0 && mimeTypes.length === 0)
      .map(({ id }) => `file type '${id}' needs an extension or a MIME type`),
    ...fileTypes.flatMap(({ id, content }) =>
      content.flatMap(({ magic, text }) => {
        const rule = `a content rule of file type '${id}'`;
        if ((magic !== undefined) === (text === true))
          return [`${rule} needs either magic or text, not both or neither`];
        const isBeyond = magic?.some(({ offset, hex }) => offset + hex.length / 2 > CONTENT_PROBE_BYTES);
        return isBeyond ? [`${rule} reads past the first ${CONTENT_PROBE_BYTES} bytes`] : [];
      }),
    ),
  ];
}

function renditionProblems(manifest: PluginManifest): string[] {
  const { renditions } = manifest.contributes;
  if (renditions.length === 0) return [];
  return [
    ...(manifest.entry.server === undefined ? ["renditions need server code (entry.server)"] : []),
    ...(namesCapability(manifest, "renditions")
      ? []
      : ["renditions are declared without the capability renditions"]),
    ...declaredTwice(["renditions", renditions]),
  ];
}

function pageProblems(manifest: PluginManifest): string[] {
  const { commands, viewers, editors = [], pages, screens = [] } = manifest.contributes;
  const opened = new Set([...pages, ...screens].map(({ id }) => id));
  return [
    ...[...viewers, ...pages].flatMap(({ id, page }) =>
      page === undefined || page.includes("/")
        ? []
        : [`page '${page}' of '${id}' must be in a folder (such as 'ui/')`],
    ),
    ...viewers.flatMap((viewer) => viewerProblems(viewer, manifest)),
    ...editors.flatMap(({ id, screen }) => [
      ...undeclaredScreen(`editor '${id}'`, screen, manifest),
      ...unreadableScreen(`editor '${id}'`, manifest),
    ]),
    ...(pages.length > 0 && !namesCapability(manifest, "frame.tab")
      ? ["pages are declared without the capability frame.tab"]
      : []),
    ...(screens.length > 0 && !namesCapability(manifest, "screens")
      ? ["screens are declared without the capability screens"]
      : []),
    ...shortcutProblems([...viewers, ...pages, ...screens]),
    ...commands.flatMap(({ id, page }) =>
      page === undefined || opened.has(page)
        ? []
        : [`command '${id}' opens the page '${page}', which is not declared`],
    ),
    ...commands.flatMap(({ id, page }) =>
      page !== undefined && viewers.some(({ screen }) => screen === page)
        ? [`command '${id}' opens the screen '${page}', which is a viewer's and needs a file`]
        : [],
    ),
    ...commands.flatMap(({ id, page }) =>
      page !== undefined && editors.some(({ screen }) => screen === page)
        ? [`command '${id}' opens the screen '${page}', which is an editor's and needs a file`]
        : [],
    ),
  ];
}

/** A viewer shows a page or a screen, and says of it only what goes with that. */
function viewerProblems(
  { id, page, screen, reads, mobile, shortcuts }: Contributed<"viewers">,
  manifest: PluginManifest,
): string[] {
  const viewer = `viewer '${id}'`;
  if ((page === undefined) === (screen === undefined))
    return [`${viewer} needs either page or screen, not both or neither`];
  if (screen === undefined)
    return [
      ...(mobile === undefined ? [`${viewer} has a page, so it needs mobile`] : []),
      ...(reads === undefined ? [] : [`${viewer} has a page, which reads by itself, so it takes no reads`]),
    ];
  return [
    ...undeclaredScreen(viewer, screen, manifest),
    ...(mobile === undefined
      ? []
      : [`${viewer} shows a screen, which every device has, so it takes no mobile`]),
    ...(shortcuts === undefined || shortcuts.length === 0
      ? []
      : [`${viewer} shows a screen, so its shortcuts belong to '${screen}'`]),
    ...unreadableScreen(viewer, manifest),
  ];
}

/** The screen that a viewer or an editor shows is one of its plugin's. */
function undeclaredScreen(who: string, screen: string, { contributes }: PluginManifest): string[] {
  const isDeclared = (contributes.screens ?? []).some((each) => each.id === screen);
  return isDeclared ? [] : [`${who} shows the screen '${screen}', which is not declared`];
}

/** A viewer's or an editor's screen shows a file, so its plugin reads files. */
function unreadableScreen(who: string, { permissions }: PluginManifest): string[] {
  return permissions.fs === "read"
    ? []
    : [`${who} shows a screen, so the plugin needs the permission fs: read`];
}

/** Two of the same name or with the same first key. The keys of a viewer hold by its id, which a page or a screen may have too. */
function shortcutProblems(places: readonly Pick<Contributed<"viewers">, "id" | "shortcuts">[]): string[] {
  const names = new Set<string>();
  const nameOf = new Map<string, string>();
  return places.flatMap(({ id: place, shortcuts = [] }) =>
    shortcuts.flatMap(({ id, keys }) => {
      const isTwice = names.has(`${place} ${id}`);
      names.add(`${place} ${id}`);
      const taken = keys.flatMap((key) => {
        const other = nameOf.get(`${place} ${key}`) ?? id;
        nameOf.set(`${place} ${key}`, other);
        return other === id
          ? []
          : [`shortcuts '${other}' and '${id}' of '${place}' both begin with the key '${key}'`];
      });
      return [...(isTwice ? [`shortcut '${id}' of '${place}' is declared twice`] : []), ...taken];
    }),
  );
}

function downloadProblems(manifest: PluginManifest): string[] {
  const packing = manifest.contributes.operations.filter(({ download }) => download !== undefined);
  return packing.flatMap(({ id, output }) => {
    const role = `operation '${id}' has the download role`;
    return [
      ...(output === "file" ? [] : [`${role} but does not write one file`]),
      ...(namesCapability(manifest, "operation.download")
        ? []
        : [`${role} without the capability operation.download`]),
    ];
  });
}

function entryProblems({ entry: { server, runtime } }: PluginManifest): string[] {
  if (server === undefined || server.endsWith(".wasm") === (runtime === "wasm")) return [];
  return [`server entry '${server}' does not match runtime '${runtime}'`];
}

function namesCapability({ capabilities }: PluginManifest, name: string): boolean {
  return capabilities.requires.includes(name) || capabilities.uses.includes(name);
}
