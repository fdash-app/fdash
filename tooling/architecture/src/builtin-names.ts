/**
 * fdash asks what a plugin declares (a viewer's extensions, a role, a capability), never which plugin it is: the
 * plugins that come with it are plugins as any other (ADR-0060). So no source of the apps, the packages or the core names
 * the id of one, or of something it contributes.
 */

import ts from "typescript";

/** Why a source may still say a word that is the id of a built-in plugin too. By file, then by the word. */
export const OTHER_MEANINGS: Readonly<Record<string, Readonly<Record<string, string>>>> = {
  "packages/contracts/src/plugins/command-categories.ts": {
    checksum: "a category that commands of any plugin join",
  },
  "packages/web-core/src/commands/command-icons.ts": { checksum: "the name of an icon" },
  "packages/web-core/src/modules/command-categories/well-known.ts": { checksum: "the name of an icon" },
  "packages/contracts/src/plugins/handshake.ts": { renditions: "a capability of the plugin API" },
  "packages/contracts/src/plugins/manifest-rules.ts": {
    renditions: "a capability and a field of the manifest",
  },
  "packages/plugin-sdk/src/testing/harness.ts": { renditions: "an export of the plugin API" },
  "packages/fdash-plugin-sdk/src/bindings.rs": { renditions: "an export of the plugin API" },
  "rust/crates/adapters/src/plugins/host_calls.rs": { renditions: "a function of the plugin API" },
  "rust/crates/application/src/ports/plugin_guest.rs": { renditions: "a function of the plugin API" },
  "rust/crates/adapters/src/plugins/package/zip_extract.rs": { checksum: "the word in a sentence" },
  "rust/crates/adapters/src/renditions/fs_rendition_cache.rs": { renditions: "the word in a sentence" },
  "rust/crates/adapters/src/renditions/rendition_index.rs": { renditions: "a table of the database" },
  "rust/crates/application/src/plugins/check_manifest.rs": {
    renditions: "a capability and a field of the manifest",
  },
  "rust/crates/server/src/composition/stores.rs": {
    renditions: "the folder of the cache and the name of its log lines",
  },
  "rust/crates/adapters/src/plugins/builtin_manifests.rs": {
    "file-types": "a module of tests, about the manifests of the built-in plugins",
  },
};

/** The folder of a feature module that a file lies in: what `pnpm check:module-removal` takes away as a whole. */
const MODULE_FOLDER =
  /^(?:(?:apps\/web|packages\/(?:web-core|contracts))\/src\/modules|rust\/modules)\/[^/]+\//;

/**
 * The lines of the list as `file: word`. Those of a file in a module go with the module's folder; while the folder
 * stands, a line that no source answers any more is stale, as every other one.
 */
export function allowedNames(
  meanings: typeof OTHER_MEANINGS,
  isThere: (folder: string) => boolean,
): string[] {
  return Object.entries(meanings).flatMap(([file, words]) => {
    const folder = MODULE_FOLDER.exec(file)?.[0];
    return folder !== undefined && !isThere(folder)
      ? []
      : Object.keys(words).map((word) => `${file}: ${word}`);
  });
}

/** The ids in a manifest: the plugin's, and those of what it contributes that carry its name. */
export function idsOf(manifest: string): string[] {
  const ids = [...manifest.matchAll(/"id":\s*"([^"]+)"/g)].map(([, id = ""]) => id);
  const [plugin] = ids;
  return plugin === undefined ? [] : ids.filter((id) => id === plugin || id.startsWith(`${plugin}.`));
}

const isImport = (node: ts.Node): boolean =>
  ts.isImportDeclaration(node) ||
  ts.isImportTypeNode(node) ||
  (ts.isExportDeclaration(node) && node.moduleSpecifier !== undefined) ||
  (ts.isCallExpression(node) && node.expression.kind === ts.SyntaxKind.ImportKeyword);

/** The texts of a TypeScript source, without comments and the paths of what it imports, whose folders are named by what is in them. */
function textsOf(file: string, source: string): string[] {
  const found: string[] = [];
  const look = (node: ts.Node): void => {
    if (isImport(node)) return;
    if (ts.isStringLiteralLike(node) || ts.isTemplateLiteralToken(node)) found.push(node.text);
    ts.forEachChild(node, look);
  };
  look(ts.createSourceFile(file, source, ts.ScriptTarget.Latest));
  return found;
}

/** The texts of a Rust source, without comments and `#[cfg(test)]` modules (rustfmt's layout). */
function rustTextsOf(source: string): string[] {
  const code = source.replace(/^#\[cfg\(test\)\]\r?\nmod \w+ \{\r?\n[\s\S]*?^\}$/gm, "");
  // A comment is matched too, so that what stands in it is not taken for a text.
  const parts = code.matchAll(/\/\/.*$|\/\*[\s\S]*?\*\/|'(?:"|\\")'|"((?:[^"\\]|\\.)*)"/gm);
  return [...parts].flatMap(([, text]) => (text === undefined ? [] : [text]));
}

/** Whether an id stands in a text, also as a part of an address, of a template or of a longer id. */
const names = (text: string, id: string): boolean =>
  text.split(/[^\w.-]+/).some((word) => word === id || word.startsWith(`${id}.`));

/** The ids that a source names, each once. */
export function namedIds(file: string, source: string, ids: ReadonlySet<string>): string[] {
  const texts = file.endsWith(".rs") ? rustTextsOf(source) : textsOf(file, source);
  return [...ids].filter((id) => texts.some((text) => names(text, id)));
}
