import { definePlugin } from "@fdash-app/plugin-sdk/server";
import { createPluginHarness, type ScreenPreviews } from "@fdash-app/plugin-sdk/testing";
import { contacts } from "../../../packages/plugin-sdk/src/screen/samples/contacts.ts";
import { duplicates } from "../../../packages/plugin-sdk/src/screen/samples/duplicates.ts";
import { greeting } from "../../../packages/plugin-sdk/src/screen/samples/greeting.ts";
import { hardCases } from "../../../packages/plugin-sdk/src/screen/samples/hard-cases.ts";
import { health } from "../../../packages/plugin-sdk/src/screen/samples/health.ts";
import { looseParts } from "../../../packages/plugin-sdk/src/screen/samples/loose-parts.ts";
import { reader } from "../../../packages/plugin-sdk/src/screen/samples/reader.ts";
import { shelf } from "../../../packages/plugin-sdk/src/screen/samples/shelf.ts";
import { shortcuts } from "../../../packages/plugin-sdk/src/screen/samples/shortcuts.ts";
import { SHORTCUTS } from "../../../packages/plugin-sdk/src/screen/samples/shortcuts-in-manifest.ts";
import { facts } from "./facts.ts";
import { library } from "./library.ts";

const people = (count: number) =>
  Array.from({ length: count }, (_, at) => ({
    id: `c${at}`,
    team: ["Sales", "Support", "Development"][Math.floor((at * 3) / count)] ?? "Sales",
    isListed: at % 5 === 0,
    name: `Person ${at}`,
    phone: `+420 600 ${String(at).padStart(6, "0")}`,
  }));

const copies = (count: number) =>
  Array.from({ length: count }, (_, at) => ({
    id: `g${at}`,
    size: `${at + 1} MB`,
    copies: ["Docs", "Backup"].map((folder) => ({
      key: `${folder}/${at}`,
      path: { rootId: "work", mounts: [], segments: [] },
      name: `photo-${at}.jpg`,
      folder,
    })),
  }));

/** `pnpm preview:screens tooling/sample-screens/src/samples.preview.ts` */
export const previews = {
  Library: { screen: library, samples: { "10,000 tracks": {} } },
  Contacts: {
    screen: contacts,
    samples: { few: { kv: { contacts: people(9) } }, many: { kv: { contacts: people(2_000) } }, none: {} },
  },
  Duplicates: {
    screen: duplicates,
    samples: { some: { kv: { groups: copies(12) } }, none: {} },
  },
  Greeting: { screen: greeting, samples: { empty: {}, "a name": { kv: { name: "Ada" } } } },
  Shelf: { screen: shelf, samples: { books: {} } },
  Shortcuts: { screen: shortcuts, samples: { "their first keys": { shortcuts: SHORTCUTS } } },
  Facts: {
    screen: facts,
    samples: {
      "three files": {
        harness: createPluginHarness(definePlugin({}), {
          files: { "a.facts": "First", "b.facts": "Second", "c.facts": "Third" },
        }),
        file: "b.facts",
      },
    },
  },
  Reader: { screen: reader, samples: { notes: {} } },
  Health: { screen: health, samples: { "five disks": {} } },
  "Loose parts": { screen: looseParts, samples: { "no topics yet": {} } },
  "Hard cases": { screen: hardCases, samples: { plain: {} } },
} satisfies ScreenPreviews;
