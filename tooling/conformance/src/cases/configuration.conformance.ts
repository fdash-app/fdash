import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { useTestedCore } from "../harness/core.ts";

interface Roots {
  readonly roots: readonly {
    readonly path: { readonly rootId: string };
    readonly label: string;
    readonly capabilities: { readonly writable: boolean; readonly nameRules?: { readonly charset: string } };
  }[];
  readonly home?: unknown;
}

const rootsOf = async (response: Promise<Response>) => (await (await response).json()) as Roots;

describe("the storage that the core is given", () => {
  const core = useTestedCore({
    roots: [{ id: "media" }, { id: "archive", readOnly: true }, { id: "share", windowsNames: true }],
  });

  it("is its list, in its order, with what each folder takes", async () => {
    const { roots, home } = await rootsOf(core().request("/roots"));
    expect(roots.map((root) => [root.path.rootId, root.label, root.capabilities.writable])).toEqual([
      ["media", "media", true],
      ["archive", "archive", false],
      ["share", "share", true],
    ]);
    expect(roots[2]?.capabilities.nameRules?.charset).toBe("windows");
    // A server has no home folder of a user.
    expect(home).toBeUndefined();
  });
});

describe("a core without any storage", () => {
  const core = useTestedCore({ roots: [] });

  it("starts, and has no root", async () => {
    expect((await rootsOf(core().request("/roots"))).roots).toEqual([]);
  });
});

describe("the configuration file", () => {
  const core = useTestedCore();

  it("says nothing of what fdash works with: roots in it stop the start", async () => {
    await writeFile(join(core().config, "fdash.toml"), '[[roots]]\nid = "media"\npath = "/data/media"\n');
    await core().kill();
    await expect(core().startAgain()).rejects.toThrow(/Invalid configuration[\s\S]*roots/);
  });
});
