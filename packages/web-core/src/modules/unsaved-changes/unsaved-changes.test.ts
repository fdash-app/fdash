import type { ChangedFileDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { unsavedChangesCommands } from "./unsaved-changes-commands.ts";
import { listedChanges, withChangedFile } from "./unsaved-list.ts";

const file = (id: string, changedAt: number): ChangedFileDto => ({
  id,
  path: { rootId: "work", segments: [id] },
  plugin: "text-editor",
  original: { sha256: "0".repeat(64), size: 0, step: 0 },
  lastStep: 1,
  size: 1,
  startedAt: 1,
  changedAt,
  claim: { id: "c", view: "v" },
});

describe("the unsaved changes", () => {
  it("takes what an event says of a file, and drops it once nothing is kept", () => {
    const list = [file("a", 1), file("b", 2)];
    const later = withChangedFile(list, { file: file("a", 3) });
    expect(listedChanges(later).map((each) => [each.id, each.changedAt])).toEqual([
      ["a", 3],
      ["b", 2],
    ]);
    expect(withChangedFile(later, { file: file("a", 3), ended: "saved" }).map(({ id }) => id)).toEqual(["b"]);
  });

  it("offers the list only while there is something in it", () => {
    let count = 0;
    let shown = 0;
    const [command] = unsavedChangesCommands({ count: () => count, show: () => shown++ });
    expect(command?.isEnabled?.({} as never)).toBe(false);
    count = 1;
    expect(command?.isEnabled?.({} as never)).toBe(true);
    void command?.run({} as never);
    expect(shown).toBe(1);
  });
});
