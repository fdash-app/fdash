import { routes } from "@fdash-app/contracts";
import { expect, it } from "vitest";
import { screenRights } from "./text-source.ts";

it("asks for a screen at the addresses that take a plugin instead of a token", () => {
  const rights = screenRights("notes", { rootId: "media", segments: ["a.log"] }, () => undefined);
  const query = { token: "screen", encoding: "utf-8" };
  const asked = { encoding: "utf-8", path: "/media/a.log", plugin: "notes" };
  for (const [scan, file] of [
    [routes.textLines, routes.fileLines],
    [routes.textMatches, routes.fileMatches],
    [routes.content, routes.content],
  ] as const)
    expect(rights.asked({ path: scan.path, query })).toEqual({ path: file.path, query: asked });
});
