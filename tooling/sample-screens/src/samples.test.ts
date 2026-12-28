import { type ScreenUpdate, ScreenUpdateSchema } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { FakeFiles } from "../../../packages/plugin-sdk/src/testing/fake-files.ts";
import { FakeScreenFiles } from "../../../packages/plugin-sdk/src/testing/fake-screen-files.ts";
import { ShownScreen } from "../../../packages/plugin-sdk/src/testing/shown-screen.ts";
import { TestSession } from "../../../packages/plugin-sdk/src/testing/test-session.ts";
import { ViewerList } from "../../../packages/plugin-sdk/src/testing/viewer-list.ts";
import { SCREENS } from "./screens.ts";

/** They end the plugin on purpose. */
const ENDS = new Set(["End the plugin"]);

/** The schema leaves out what it does not know, so an update with something of old comes back as another one. */
const isOfToday = (update: ScreenUpdate) => {
  expect(ScreenUpdateSchema.parse(update)).toEqual(update);
};

/** A screen opened with a file, as a viewer and from the menu of the file, with the rows of its tables. */
async function opened(id: string): Promise<TestSession> {
  const definition = SCREENS[id];
  if (definition === undefined) throw new Error(`There is no screen '${id}'`);
  const files = new FakeFiles("media", { "a.txt": "one\ntwo", "b.txt": "three" }, 0, true);
  const { file, around } = new ViewerList(files, "a.txt", undefined).opening;
  if (file === undefined || around === undefined) throw new Error("No file to open");
  const marked = [{ path: file.path, displayName: "a.txt", kind: "file" as const }];
  const session = new TestSession(
    definition,
    {},
    { file, around, files: marked },
    { files: new FakeScreenFiles(files, true) },
  );
  await session.pass(30);
  await session.say(new ShownScreen(session.updates).missingRows());
  return session;
}

/** What the user can press or go to in the first view. */
function acts({ updates }: TestSession) {
  const elements = updates.flatMap((update) => update.elements ?? []);
  const buttons = elements.filter((one) => one.type === "button" && !one.disabled && !ENDS.has(one.label));
  const tables = updates.flatMap((update) => update.rows ?? []);
  return [
    ...buttons.map(({ id }) => ({ type: "press" as const, id })),
    ...tables.flatMap(({ table, rows }) =>
      rows
        .filter(({ heading }) => heading === undefined)
        .slice(0, 1)
        .map(({ key }) => ({ type: "cursor" as const, id: table, row: key })),
    ),
  ];
}

describe("the elements of the sample screens", () => {
  it.each(Object.keys(SCREENS))("%s has only those of today's schema", async (id) => {
    const first = await opened(id);
    expect(first.updates[0]?.elements).not.toHaveLength(0);
    first.updates.forEach(isOfToday);
    for (const act of acts(first)) {
      const session = await opened(id);
      await session.say([act]);
      session.updates.forEach(isOfToday);
      session.session.close();
    }
    first.session.close();
  });

  it("fails on an element with a field of old", () => {
    const button = { type: "button" as const, id: "root.0", label: "Settings" };
    const updateOf = (element: typeof button) => ({ version: 1, answers: 0, elements: [element] });
    expect(() => isOfToday(updateOf(button))).not.toThrow();
    const old = { ...button, rare: true };
    expect(() => isOfToday(updateOf(old))).toThrow("to deeply equal");
  });
});
