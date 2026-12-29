import type { ScreenDefinition } from "@fdash-app/plugin-sdk/screen";
import { duplicates } from "../../../packages/plugin-sdk/src/screen/samples/duplicates.ts";
import { greeting } from "../../../packages/plugin-sdk/src/screen/samples/greeting.ts";
import { hardCases } from "../../../packages/plugin-sdk/src/screen/samples/hard-cases.ts";
import { health } from "../../../packages/plugin-sdk/src/screen/samples/health.ts";
import { importer } from "../../../packages/plugin-sdk/src/screen/samples/importer.ts";
import { looseParts } from "../../../packages/plugin-sdk/src/screen/samples/loose-parts.ts";
import { reader } from "../../../packages/plugin-sdk/src/screen/samples/reader.ts";
import { rename } from "../../../packages/plugin-sdk/src/screen/samples/rename.ts";
import { shelf } from "../../../packages/plugin-sdk/src/screen/samples/shelf.ts";
import { shortcuts } from "../../../packages/plugin-sdk/src/screen/samples/shortcuts.ts";
import { albumList } from "./albums.ts";
import { backup } from "./backup.ts";
import { bare } from "./bare.ts";
import { covers } from "./covers.ts";
import { facts } from "./facts.ts";
import { fullBar } from "./full-bar.ts";
import { library } from "./library.ts";
import { lines } from "./lines.ts";
import { log } from "./log.ts";
import { lookup } from "./lookup.ts";
import { notes } from "./notes.ts";
import { pictures } from "./pictures.ts";
import { workbench } from "./workbench.ts";

/** The sample screens by their full id. */
export const SCREENS: Readonly<Record<string, ScreenDefinition>> = {
  "sample-screens.library": library,
  "sample-screens.greeting": greeting,
  "sample-screens.importer": importer,
  "sample-screens.duplicates": duplicates,
  "sample-screens.rename": rename,
  "sample-screens.hard-cases": hardCases,
  "sample-screens.health": health,
  "sample-screens.loose-parts": looseParts,
  "sample-screens.covers": covers,
  "sample-screens.notes": notes,
  "sample-screens.albums": albumList,
  "sample-screens.backup": backup,
  "sample-screens.pictures": pictures,
  "sample-screens.shelf": shelf,
  "sample-screens.full-bar": fullBar,
  "sample-screens.lookup": lookup,
  "sample-screens.bare": bare,
  "sample-screens.shortcuts": shortcuts,
  "sample-screens.facts": facts,
  "sample-screens.reader": reader,
  "sample-screens.lines": lines,
  "sample-screens.log": log,
  "sample-screens.workbench": workbench,
};
