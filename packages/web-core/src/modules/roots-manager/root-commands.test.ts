import { describe, expect, it, vi } from "vitest";
import { rootRows } from "../../listing/listing-view.ts";
import { fakeBrowseContext } from "../../testing/fake-browse-context.ts";
import { rootCommands } from "./root-commands.ts";

const rows = rootRows([
  {
    path: { rootId: "media", segments: [] },
    label: "Media",
    capabilities: {
      writable: true,
      caseSensitive: true,
      supportsSymlinks: true,
      supportsPosixPermissions: true,
    },
  },
]);

describe("Hide", () => {
  it("hides the root under the cursor of the roots overview", async () => {
    const hide = vi.fn();
    const [command] = rootCommands({ hide });
    const context = fakeBrowseContext({ rowsOf: () => rows });
    expect(command?.isEnabled?.(context)).toBe(true);
    await command?.run(context);
    expect(hide).toHaveBeenCalledWith("media");
  });

  it("is offered nowhere else", () => {
    const [command] = rootCommands({ hide: () => undefined });
    expect(command?.isEnabled?.(fakeBrowseContext())).toBe(false);
  });
});
