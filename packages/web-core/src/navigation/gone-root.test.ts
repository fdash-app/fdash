import { describe, expect, it } from "vitest";
import { isRootGone } from "./gone-root.ts";

const roots = [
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
];

describe("a location in a root", () => {
  it("is gone when the core does not list the root", () => {
    expect(isRootGone({ rootId: "media", segments: ["Movies"] }, roots)).toBe(false);
    expect(isRootGone({ rootId: "f1", segments: [] }, roots)).toBe(true);
  });

  it("goes with the root of its archive, for a mount", () => {
    const mounted = (rootId: string) => ({
      rootId: "mount-1",
      mount: { source: { rootId, segments: ["a.zip"] } },
      segments: [],
    });
    expect(isRootGone(mounted("media") as never, roots)).toBe(false);
    expect(isRootGone(mounted("f1") as never, roots)).toBe(true);
  });
});
