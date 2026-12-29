import { ListPluginsResponseSchema } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { useTestedCore } from "../harness/core.ts";

/** What the list of plugins says of a command, which clients draw their menus from. */
describe("the commands of a plugin", { timeout: 60_000 }, () => {
  const core = useTestedCore({ plugins: true });

  it("carry the category and the short title of the manifest, and nothing where it has none", async () => {
    const response = await core().request("/plugins");
    const { plugins } = ListPluginsResponseSchema.parse(await response.json());
    const commands = plugins.find((plugin) => plugin.id === "notes")?.commands ?? [];
    expect(commands.find((command) => command.id === "notes.keep")).toMatchObject({
      title: "Keep the names",
      shortTitle: "Names",
      category: "new",
    });
    const plain = commands.find((command) => command.id === "notes.forget");
    expect(plain).toBeDefined();
    expect(plain).not.toHaveProperty("shortTitle");
  });
});
