import { readFileSync } from "node:fs";
import { API_PREFIX, type RouteContract, routes } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";

/**
 * What the example deployment lets pass without a login (`deploy/authelia/configuration.yml`): what plugin pages ask,
 * whose sandboxed frames send no cookies (brief 8.7), and nothing else, because fdash asks nobody who they are.
 */
const CONFIGURATION = "deploy/authelia/configuration.yml";

/** Routes without a token that pass, each with its reason. */
const OPEN = new Set([
  // The files of plugin pages hold no user data.
  "pluginAsset",
]);

/** The `resources` of the rules whose policy is `bypass`. */
function bypassed(configuration: string): RegExp[] {
  const [, rules = ""] = configuration.split(/^ {2}rules:$/m);
  const [ofAccess = ""] = rules.split(/^\S/m);
  const passing = ofAccess.split(/^ {4}- /m).filter((rule) => /^ {6}policy: bypass$/m.test(rule));
  return passing.flatMap((rule) =>
    Array.from(rule.matchAll(/^ {8}- "(.+)"$/gm), ([, resource = ""]) => new RegExp(resource)),
  );
}

/** A path as a request has it. */
const pathOf = ({ path }: RouteContract) =>
  `${API_PREFIX}${path.replaceAll(/:\w+/g, "some").replace("*", "dist/ui/index.html")}`;

/** A route that a token alone opens, as its contract says. */
const takesToken = ({ identity, query }: RouteContract) =>
  identity === "none" && query?.safeParse({}).error?.issues.some(({ path }) => path[0] === "token") === true;

describe("the login of the example deployment", () => {
  const rules = bypassed(readFileSync(CONFIGURATION, "utf8"));
  const passes = (url: string) => rules.some((rule) => rule.test(url));
  const all: [string, RouteContract][] = Object.entries(routes);

  it("lets exactly the files of plugin pages and the routes with a token pass", () => {
    const expected = all.filter(([name, route]) => OPEN.has(name) || takesToken(route)).map(([name]) => name);
    expect(expected).toEqual(expect.arrayContaining(["pluginAsset", "capabilityContent"]));
    for (const question of ["", "?token=a.b", "?path=%2Fmedia&next=/api/v1/fs/cap?token=a.b"])
      expect(all.filter(([, route]) => passes(pathOf(route) + question)).map(([name]) => name)).toEqual(
        expected,
      );
  });

  it("lets nothing pass that only begins or ends like them", () => {
    const paths = all.filter(([, route]) => takesToken(route)).map(([, route]) => pathOf(route));
    for (const path of paths)
      for (const other of [`${path}/more`, `${path}s`, `${path}/../list`, `/x${path}`, `/?a=${path}`])
        expect([other, passes(other)]).toEqual([other, false]);
    expect(["/", "/index.html", `${API_PREFIX}/events`].filter(passes)).toEqual([]);
  });
});
