import {
  type JsonValue,
  ScreenMessageSchema,
  type ScreenOpening,
  ScreenOpeningSchema,
  type ScreenUpdate,
  ScreenUpdateSchema,
} from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { FakeFiles } from "../testing/fake-files.ts";
import { FakeScreenFiles } from "../testing/fake-screen-files.ts";
import { numbered, type Said, TestSession } from "../testing/test-session.ts";
import { contacts } from "./samples/contacts.ts";
import { draft } from "./samples/draft.ts";
import { duplicates } from "./samples/duplicates.ts";
import { greeting } from "./samples/greeting.ts";
import { hardCases } from "./samples/hard-cases.ts";
import { health } from "./samples/health.ts";
import { importer } from "./samples/importer.ts";
import { looseParts } from "./samples/loose-parts.ts";
import { reader } from "./samples/reader.ts";
import { remarks } from "./samples/remarks.ts";
import { rename } from "./samples/rename.ts";
import { shelf } from "./samples/shelf.ts";
import { shortcuts } from "./samples/shortcuts.ts";
import { tags } from "./samples/tags.ts";

interface SessionFile {
  readonly opening: ScreenOpening;
  readonly kv: Record<string, JsonValue>;
  /** The files of the root `media`, whose texts a viewer reads. */
  readonly files?: Record<string, string>;
  readonly steps: readonly {
    readonly what: string;
    /** The plugin was started again: the screen opens with what it saved last. */
    readonly restart?: true;
    /** What a task stores before the messages come. */
    readonly kv?: Record<string, JsonValue>;
    readonly messages?: readonly Said[];
    /** How long after the messages, 30 without it. */
    readonly ms?: number;
    readonly updates: readonly ScreenUpdate[];
  }[];
}

/** The files of the contracts, as text: the test compares whole files, and `vitest -u` writes what changed. */
const read = async (name: string) =>
  ((await import(`../../../contracts/screens/sessions/${name}.json`)) as { readonly default: SessionFile })
    .default;

/** The same sessions prove an SDK in another language: same screen, same messages, same updates. */
describe.each([
  ["greeting", greeting],
  ["tags", tags],
  ["importer", importer],
  ["rename", rename],
  ["duplicates", duplicates],
  ["contacts", contacts],
  ["hard-cases", hardCases],
  ["health", health],
  ["loose-parts", looseParts],
  ["shortcuts", shortcuts],
  ["shelf", shelf],
  ["remarks", remarks],
  ["reader", reader],
  ["draft", draft],
])("the session '%s'", (name, definition) => {
  it("answers the messages with the updates written down", async () => {
    const file = await read(name);
    const written: ScreenUpdate[][] = [];
    let { state } = file.opening;
    const files = new FakeScreenFiles(new FakeFiles("media", file.files ?? {}, 0, true), true);
    let test = new TestSession(definition, file.kv, ScreenOpeningSchema.parse(file.opening), { files });
    for (const { restart, kv = {}, messages = [], ms = 30 } of file.steps) {
      if (restart) {
        test.session.close();
        state = test.state ?? state;
        test = new TestSession(
          definition,
          Object.fromEntries(test.kv),
          { ...file.opening, state },
          { files },
        );
      }
      for (const [key, value] of Object.entries(kv)) test.kv.set(key, value);
      const answered = await test.say(messages, ms);
      written.push(answered);
      for (const update of answered) expect(ScreenUpdateSchema.parse(update)).toEqual(update);
      for (const said of messages) ScreenMessageSchema.parse(numbered(said, 1, 1));
    }
    const steps = file.steps.map((step, index) => ({ ...step, updates: written[index] ?? [] }));
    await expect(`${JSON.stringify({ ...file, steps }, null, 2)}\n`).toMatchFileSnapshot(
      `../../../contracts/screens/sessions/${name}.json`,
    );
  });
});
