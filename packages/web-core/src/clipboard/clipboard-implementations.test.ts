import type { JobDto, VfsPathDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import type { ClipboardActions } from "./clipboard-actions.ts";
import { draftClipboard } from "./draft-clipboard.ts";
import { systemClipboard } from "./system-clipboard.ts";

const source: VfsPathDto = { rootId: "work", segments: ["a.txt"] };
const target: VfsPathDto = { rootId: "work", segments: ["target"] };

/** What each implementation asks of its calls, the same way for both. */
function recorded() {
  const asked: unknown[] = [];
  const draft = { id: "j1", status: "draft", createdAt: 1, draft: { kind: "transfer" } } as unknown as JobDto;
  const implementations: Record<string, ClipboardActions> = {
    drafts: draftClipboard([draft], {
      create: (mode, sources) => void asked.push([mode, sources]),
      paste: (_jobId, targetDir) => void asked.push(["paste", targetDir]),
      discard: () => void asked.push(["clear"]),
    }),
    system: systemClipboard({
      write: (mode, sources) => void asked.push([mode, sources]),
      paste: (targetDir) => void asked.push(["paste", targetDir]),
    }),
  };
  return { asked, implementations };
}

describe.each(["drafts", "system"])("the clipboard as %s", (name) => {
  it("takes a copy and a cut and pastes into a folder", async () => {
    const { asked, implementations } = recorded();
    const clipboard = implementations[name];
    await clipboard?.copy([source]);
    await clipboard?.cut([source]);
    await clipboard?.paste(target);
    expect(clipboard?.canPaste).toBe(true);
    expect(asked).toEqual([
      ["copy", [source]],
      ["cut", [source]],
      ["paste", target],
    ]);
  });
});

describe("the clipboard of the computer", () => {
  it("is not cleared by fdash, unlike a draft", async () => {
    const { asked, implementations } = recorded();
    expect([implementations.drafts?.canClear, implementations.system?.canClear]).toEqual([true, false]);
    await implementations.system?.clear();
    expect(asked).toEqual([]);
  });

  it("offers a paste without having copied anything, a draft only with one", () => {
    const nothing = () => undefined;
    expect(draftClipboard([], { create: nothing, paste: nothing, discard: nothing }).canPaste).toBe(false);
    expect(systemClipboard({ write: nothing, paste: nothing }).canPaste).toBe(true);
  });
});
