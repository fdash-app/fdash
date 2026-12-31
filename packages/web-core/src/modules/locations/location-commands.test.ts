import { describe, expect, it, vi } from "vitest";
import { rootRows } from "../../listing/listing-view.ts";
import { rootsView } from "../../roots/app-root.ts";
import { fakeBrowseContext } from "../../testing/fake-browse-context.ts";
import { locationCommands } from "./location-commands.ts";

const rows = rootRows(
  rootsView([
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
  ]).locations,
);

describe("Hide", () => {
  it("hides the location under the cursor of the roots overview", async () => {
    const hide = vi.fn();
    const [command] = locationCommands({ hide });
    const context = fakeBrowseContext({ rowsOf: () => rows });
    expect(command?.isEnabled?.(context)).toBe(true);
    await command?.run(context);
    expect(hide).toHaveBeenCalledWith({ rootId: "media", segments: [] });
  });

  it("is offered nowhere else", () => {
    const [command] = locationCommands({ hide: () => undefined });
    expect(command?.isEnabled?.(fakeBrowseContext())).toBe(false);
  });
});
