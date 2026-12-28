import { describe, expect, it } from "vitest";
import { PUBLIC_PREFIX, type RouteContract } from "./route.ts";
import { routes } from "./routes.ts";

/** Below the prefix without a token, each with its reason. */
const WITHOUT_TOKEN = new Set([
  // The files of plugin pages are the plugin's own code, the same for every user, and hold no user data.
  "pluginAsset",
]);

/** Answer without a user and stay behind the login, each with its reason. */
const BEHIND_LOGIN = new Set([
  // For whoever runs the server, from inside; it tells the version, and no page of a plugin asks it.
  "health",
]);

const all: [string, RouteContract][] = Object.entries(routes);
const names = (chosen: (route: RouteContract) => boolean) =>
  all.flatMap(([name, route]) => (chosen(route) ? [name] : []));

/** Refuses a request without a token. */
const needsToken = ({ query }: RouteContract) =>
  query?.safeParse({}).error?.issues.some(({ path }) => path[0] === "token") === true;

/** What a proxy with a login lets pass is one prefix (brief 12), so where a route lies says who may ask it. */
describe("the routes below the public prefix", () => {
  const isPublic = ({ path }: RouteContract) => path.startsWith(`${PUBLIC_PREFIX}/`);

  it("are those that ask for no user, and the files of plugin pages", () => {
    const found = names(isPublic);
    const withoutUser = names(({ identity }) => identity === "none");
    expect(found.filter((name) => !WITHOUT_TOKEN.has(name))).toEqual(
      withoutUser.filter((name) => !BEHIND_LOGIN.has(name)),
    );
    expect(found).toEqual(expect.arrayContaining([...WITHOUT_TOKEN]));
    expect(withoutUser).toEqual(expect.arrayContaining([...BEHIND_LOGIN]));
  });

  it("only answer, and to a token", () => {
    for (const [name, route] of all.filter(([, route]) => isPublic(route))) {
      expect([name, route.method, route.mutating]).toEqual([name, "GET", false]);
      expect([name, needsToken(route)]).toEqual([name, !WITHOUT_TOKEN.has(name)]);
    }
  });

  it("are the only ones that take a token", () => {
    expect(names((route) => needsToken(route) && !isPublic(route))).toEqual([]);
  });
});
