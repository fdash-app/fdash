import { readFile } from "node:fs/promises";
import { join } from "node:path";
import * as contracts from "@fdash-app/contracts";
import { FRAME_THEME_TOKENS } from "@fdash-app/web-core";
import { REPOSITORY_ROOT, readWitSources } from "@fdash-app/wit-codegen";
import { declarationFacts } from "./declaration-facts.ts";
import type { CurrentApi } from "./judge.ts";
import { notationFacts } from "./notation-sample.ts";
import { SchemaReader } from "./schema-reader.ts";
import { type ApiShape, type JsonSchema, shapeOf } from "./shape.ts";
import { witShape } from "./wit-shape.ts";

/**
 * What the entry of a JavaScript plugin is besides the WIT. The functions and types that are generated from the WIT are
 * not here again: `witShape` judges them for both languages.
 */
const JAVASCRIPT_FILE = "plugins/plugin-module.ts";

/**
 * The plugin API (docs/plugins.md "Versioning and compatibility"): the WIT, the entry of a JavaScript plugin, the manifest,
 * the messages of pages, and what a described screen and fdash say to each other. Not here: what a plugin takes along as a copy in its own package (the functions of the
 * SDK, its page stylesheet), which counts with the version of the SDK, and the messages between fdash and its own
 * plugin host.
 */
export async function pluginApi(): Promise<CurrentApi> {
  return {
    title: "plugin API",
    version: contracts.pluginRuntime.PLUGIN_API_VERSION,
    supported: contracts.PLUGIN_API_VERSIONS,
    versionIn: "the package version in packages/contracts/wit, then pnpm gen:plugin-runtime",
    supportedIn: "PLUGIN_API_VERSIONS (packages/contracts/src/plugins/plugin-process.ts)",
    shape: await pluginApiShape(),
  };
}

async function pluginApiShape(): Promise<ApiShape> {
  const wit = witShape(await readWitSources());
  const file = join(REPOSITORY_ROOT, "packages/contracts/src", JAVASCRIPT_FILE);
  const entry = declarationFacts(file, await readFile(file, "utf8"));
  // A page knows its own shapes of an entry and a listing by the names the plugin API has for them.
  const { PageEntrySchema: EntrySchema, PageListingSchema: DirectoryListingSchema } = contracts;
  const schemas = new SchemaReader({ ...contracts, EntrySchema, DirectoryListingSchema });
  const screens = screenParts(schemas);
  const takes = {
    ...wit.takes,
    manifest: schemas.read(contracts.PluginManifestSchema),
    "page message": schemas.read(contracts.FrameToHostSchema),
    // The WIT only calls it JSON.
    "form of a command": schemas.read(contracts.CommandFormSchemaSchema),
    // Limits that no schema has, in bytes of JSON.
    "page call task.start, input in bytes": { maximum: contracts.TASK_INPUT_MAX_BYTES },
    "page call state.save, state in bytes": { maximum: contracts.VIEW_STATE_MAX_BYTES },
    "page call kv.set, value in bytes": { maximum: contracts.PAGE_DATA_MAX_BYTES },
    ...screens.takes,
  };
  const gives: Record<string, JsonSchema> = { ...wit.gives, ...screens.gives };
  // Each on its own: a page drops a message it does not know (docs/plugins.md), so a new one is an addition.
  for (const message of contracts.HostToFrameSchema.options)
    gives[`message to a page ${message.shape.type.value}`] = schemas.read(message);
  for (const [name, { params, result }] of Object.entries(contracts.FRAME_RPC)) {
    Object.assign(takes, { [`page call ${name}`]: schemas.read(params) });
    gives[`answer to the page call ${name}`] = schemas.read(result);
  }
  return shapeOf({
    facts: { ...wit.facts, ...entry, ...notationFacts(), ...namesOfPlugins() },
    demands: wit.demands,
    takes,
    gives,
    types: { ...wit.types, ...schemas.types },
  });
}

/**
 * What goes through `screen.update` and `screen.next`, which the WIT and the event `screen.changed` only call JSON. The SDKs
 * of both languages write and read the same.
 */
function screenParts(schemas: SchemaReader): Pick<ApiShape, "takes" | "gives"> {
  const { updateBytes, elements, depth, watchedFiles, ownTextBytes } = contracts.SCREEN_LIMITS;
  const gives: Record<string, JsonSchema> = {
    "screen opening": schemas.read(contracts.ScreenOpeningSchema),
  };
  // Each on its own, as with pages: a plugin passes over a message it does not know.
  for (const message of contracts.ScreenMessageSchema.options)
    gives[`message to a screen ${message.shape.type.value}`] = schemas.read(message);
  const takes = {
    "screen update": schemas.read(contracts.ScreenUpdateSchema),
    // Limits that no schema has.
    "screen update in bytes": { maximum: updateBytes },
    "screen elements at once": { maximum: elements },
    "screen elements inside each other": { maximum: depth },
    "screen files watched": { maximum: watchedFiles },
    "screen text of its own in bytes": { maximum: ownTextBytes },
  };
  return { takes, gives };
}

/** Names plugins use that are neither types nor messages. */
function namesOfPlugins(): Record<string, string> {
  const facts: Record<string, string> = {
    "page protocol": String(contracts.FRAME_PROTOCOL_VERSION),
    // An example, as the form is only in the code that writes it.
    "page theme in the address": contracts.frameThemeFragment({ "--fd-a": "b c", "--fd-d": "#fff" }),
  };
  const withdrawn: Readonly<Record<string, string>> = contracts.WITHDRAWN_PLUGIN_CAPABILITIES;
  for (const name of contracts.PLUGIN_CAPABILITIES)
    facts[`capability ${name}`] =
      withdrawn[name] === undefined ? "offered" : `withdrawn for ${withdrawn[name]}`;
  for (const [name, capability] of Object.entries(contracts.FRAME_CALL_CAPABILITIES))
    facts[`page call ${name}`] = `needs the capability ${capability}`;
  for (const [name, type] of Object.entries(contracts.WHEN_CONTEXT_KEYS)) facts[`when key ${name}`] = type;
  for (const name of contracts.WELL_KNOWN_COMMAND_CATEGORIES) facts[`command category ${name}`] = "known";
  for (const name of FRAME_THEME_TOKENS) facts[`page theme ${name}`] = "given";
  return facts;
}
