import { manifestProblems, parsePluginManifest } from "@fdash-app/contracts";
import type { GeneratedFile } from "../generate.ts";
import { callsFile, callsOf } from "./lines.ts";
import { Random } from "./random.ts";

/** What is wrong with manifests that their schema accepts: the rules the core and the SDK of plugins share. */
export function manifestProblemVectors(count: number): GeneratedFile {
  const random = new Random("manifestProblems");
  const inputs = [
    ...Array.from({ length: count }, () => manifest(random, 0.12)),
    // Fewer mistakes, so that some have none.
    ...Array.from({ length: count }, () => manifest(random, 0.02)),
  ];
  return callsFile("rust/vectors/manifest-problems.jsonl", [
    callsOf("manifestProblems", inputs, (raw) => {
      const parsed = parsePluginManifest(raw);
      if (!parsed.success) throw new Error(`Not a manifest: ${JSON.stringify(raw)}\n${parsed.error}`);
      return manifestProblems(parsed.data);
    }),
  ]);
}

const PLUGIN = "acme";
const CAPABILITIES = ["renditions", "frame.tab", "screens", "operation.download"];

/** A manifest with something of everything; each part is wrong with the probability `wrong`. */
function manifest(random: Random, wrong: number): unknown {
  const isWrong = () => random.chance(wrong);
  const some = <T>(make: (index: number) => T): T[] =>
    Array.from({ length: random.below(3) }, (_, at) => make(at));
  /** The index keeps ids apart, unless they are to be the same. */
  const short = (index: number) => `part-${isWrong() ? 0 : index}`;
  const qualified = (kind: string, index: number) =>
    `${isWrong() ? random.pick(["acme-2", "other"]) : PLUGIN}.${kind}-${isWrong() ? 0 : index}`;
  const title = "Title";
  const page = () => (isWrong() ? "page.html" : random.pick(["ui/page.html", "dist/ui/page.html"]));
  const keys = (at: number) => [`Ctrl+${isWrong() ? 0 : at}`, ...some((index) => `Alt+${at}${index}`)];
  const shortcuts = () => some((at) => ({ id: `key${isWrong() ? 0 : at}`, title, keys: keys(at) }));
  const pages = some((at) => ({
    ...{ id: qualified("page", at), title, page: page() },
    ...{ mobile: true, shortcuts: shortcuts() },
  }));
  const screens = some((at) => ({ id: qualified("screen", at), title, shortcuts: shortcuts() }));
  const [shown, ...others] = screens;
  const opened = [...pages, ...(shown === undefined || isWrong() ? screens : others)].map(({ id }) => id);
  const viewed = () => {
    if (shown === undefined || random.chance(0.5))
      return {
        ...(isWrong() ? {} : { page: page() }),
        ...(isWrong() ? {} : { mobile: true }),
        ...(isWrong() ? { reads: "text" } : {}),
        shortcuts: shortcuts(),
      };
    return {
      screen: isWrong() ? `${PLUGIN}.missing` : shown.id,
      ...(random.chance(0.5) ? { reads: "text" } : {}),
      ...(isWrong() ? { page: page() } : {}),
      ...(isWrong() ? { mobile: false } : {}),
      ...(isWrong() ? { shortcuts: shortcuts() } : {}),
    };
  };
  /** An editor's id is its own, or wrongly that of a viewer. */
  const editor = (at: number) => ({
    id: qualified(isWrong() ? "viewer" : "editor", at),
    title,
    extensions: [".a"],
    screen: shown === undefined || isWrong() ? `${PLUGIN}.missing` : shown.id,
  });
  const when = () =>
    random.chance(wrong / 2) ? random.pick(["selectionCount >", "'open", "a b"]) : "allFiles";
  const command = (at: number) => ({
    id: qualified("command", at),
    title,
    placements: ["palette"],
    ...(random.chance(0.5) ? { when: when() } : {}),
    variants: some(() => ({ when: when(), title })),
    ...(isWrong() ? { page: `${PLUGIN}.missing` } : {}),
    ...(opened.length > 0 && random.chance(0.5) ? { page: random.pick(opened) } : {}),
  });
  const magic = () => {
    const bytes = 1 + random.below(3);
    const last = 8192 - bytes;
    return { offset: isWrong() ? last + 1 : random.pick([0, 4, last]), hex: "4f".repeat(bytes) };
  };
  const rule = () => {
    if (isWrong()) return random.pick([{}, { magic: [magic()], text: true }]);
    return random.chance(0.3) ? { text: true } : { magic: [magic(), ...some(magic)] };
  };
  const fileType = (at: number) => ({
    id: short(at),
    title,
    icon: "icon.svg",
    ...(isWrong() ? {} : random.pick([{ extensions: [".a"] }, { mimeTypes: ["text/plain"] }])),
    content: some(rule),
  });
  const operation = (at: number) => ({
    id: short(at),
    title,
    output: random.pick(["file", "file", "directory"]),
  });
  const download = { label: "Archive", extension: ".a", mime: "application/zip" };
  const packing = (at: number) => ({
    ...operation(at + 3),
    output: isWrong() ? "directory" : "file",
    download,
  });
  const named = CAPABILITIES.filter(() => !isWrong());
  const required = named.filter(() => random.chance(0.5));
  const isWasm = random.chance(0.4);
  return {
    id: PLUGIN,
    name: "Acme",
    version: "1.0.0",
    api: "*",
    permissions: { fs: isWrong() ? "none" : "read" },
    entry: {
      ...(isWrong() ? {} : { server: `dist/server.${isWasm !== isWrong() ? "wasm" : "js"}` }),
      runtime: isWasm ? "wasm" : "js",
    },
    capabilities: { requires: required, uses: named.filter((name) => !required.includes(name)) },
    contributes: {
      commands: some(command),
      columns: some((at) => ({ id: qualified("column", at), title, type: "text" })),
      forms: some((at) => ({ id: qualified("form", at), title, schema: { type: "object", properties: {} } })),
      reports: some((at) => ({
        id: qualified("report", at),
        title,
        columns: [{ id: "a", title, type: "text" }],
      })),
      fileTypes: some(fileType),
      vfsProviders: some((at) => ({ id: short(at), label: title, extensions: [".a"] })),
      operations: [...some(operation), ...some(packing)],
      viewers: some((at) => ({
        id: qualified("viewer", at),
        title,
        extensions: [".a"],
        ...viewed(),
      })),
      ...(random.chance(0.4) ? { editors: some(editor) } : {}),
      pages,
      ...(screens.length > 0 ? { screens } : {}),
      renditions: some((at) => ({ id: short(at), extensions: [".a"] })),
    },
  };
}
