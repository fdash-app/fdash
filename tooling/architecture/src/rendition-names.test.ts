import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import type { PluginDto } from "@fdash-app/contracts";
import { fileTypeTable } from "@fdash-app/web-core";
import { describe, expect, it } from "vitest";

const repo = fileURLToPath(new URL("../../../", import.meta.url));
const MODULE = join(repo, "packages/web-core/src/modules/thumbnails/index.ts");

interface Cases {
  readonly fileTypes: readonly {
    readonly id: string;
    readonly extensions: string[];
    readonly mimeTypes: string[];
  }[];
  readonly renditions: { readonly fileTypes: string[]; readonly extensions: string[] };
  readonly names: readonly (readonly [name: string, mayHave: boolean])[];
}

const plugin = (id: string, contributes: Partial<PluginDto>): PluginDto => ({
  id,
  name: id,
  version: "1.0.0",
  source: "builtin",
  status: "enabled",
  permissions: { fs: "read", network: [] },
  commands: [],
  ...contributes,
});

/**
 * The web app asks for the thumbnails that the core would make, by the same rule without sharing code. The core reads the
 * same cases (`rendition_names.rs`). Without the thumbnails module there is nothing to compare.
 */
describe.runIf(existsSync(MODULE))("which names may have a thumbnail", () => {
  it("is the same for the web app and the core", async () => {
    const file = readFileSync(join(repo, "rust/vectors/rendition-names.json"), "utf8");
    const { fileTypes, renditions, names } = JSON.parse(file) as Cases;
    const plugins = [
      plugin("file-types", {
        fileTypes: fileTypes.map((type) => ({ ...type, title: type.id, iconSvg: "<svg/>" })),
      }),
      plugin("thumbs", { renditions: [{ id: "image", ...renditions }] }),
    ];
    const { mayHaveRendition } = (await import(pathToFileURL(MODULE).href)) as {
      mayHaveRendition: (name: string, plugins: readonly PluginDto[], table: unknown) => boolean;
    };
    const table = fileTypeTable(plugins);
    expect(names.map(([name]) => [name, mayHaveRendition(name, plugins, table)])).toEqual(names);
  });
});
