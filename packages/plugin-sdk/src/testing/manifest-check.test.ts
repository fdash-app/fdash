import { describe, expect, it } from "vitest";
import { PLUGIN_API_VERSION } from "../version.ts";
import { manifestProblem } from "./manifest-check.ts";

const manifest = { id: "demo", name: "Demo", version: "1.0.0", api: `^${PLUGIN_API_VERSION}` };
const command = { id: "demo.show", title: "Show", placements: ["palette"] };
const problemOf = (contributes: object) => manifestProblem({ ...manifest, contributes });

describe("the check of a manifest before packaging", () => {
  it("takes a manifest that fdash takes", () => {
    expect(problemOf({ commands: [command] })).toBeUndefined();
  });

  it("names what fdash would refuse although the schema accepts it", () => {
    expect(problemOf({ commands: [{ ...command, id: "other.show", page: "demo.missing" }] })).toBe(
      "The manifest is not valid:\n" +
        "commands id 'other.show' must start with 'demo.'\n" +
        "command 'other.show' opens the page 'demo.missing', which is not declared",
    );
    expect(problemOf({ pages: [{ id: "demo.a", title: "A", page: "a.html", mobile: true }] })).toContain(
      "without the capability frame.tab",
    );
  });

  it("names required capabilities that fdash does not offer or no longer offers", () => {
    const requiring = (...requires: string[]) =>
      manifestProblem({ ...manifest, capabilities: { requires, uses: ["no.such", "frame.v1"] } });
    expect(requiring("commands", "frame.v2")).toBeUndefined();
    expect(requiring("commands", "no.such", "frame.v1")).toBe(
      "The manifest is not valid:\nrequires capabilities fdash does not offer: no.such, frame.v1 (use frame.v2)",
    );
  });

  it("names a broken when clause", () => {
    expect(problemOf({ commands: [{ ...command, when: "selectionCount >" }] })).toContain(
      "contributes.commands.0.when: ",
    );
  });
});
