import { readFileSync } from "node:fs";
import { API_PREFIX, PUBLIC_PREFIX, routes } from "@fdash-app/contracts";
import { expect, it } from "vitest";

/**
 * What the example deployment lets pass without a login: one prefix in every version of the API, below which every route checks a token itself or
 * serves files of plugin pages (`packages/contracts/src/http/public-routes.test.ts`).
 */
const CONFIGURATION = "deploy/authelia/configuration.yml";

/** The `resources` of the rules whose policy is `bypass`. */
function bypassed(configuration: string): string[] {
  const [, rules = ""] = configuration.split(/^ {2}rules:$/m);
  const [ofAccess = ""] = rules.split(/^\S/m);
  const passing = ofAccess.split(/^ {4}- /m).filter((rule) => /^ {6}policy: bypass$/m.test(rule));
  return passing.flatMap((rule) =>
    Array.from(rule.matchAll(/^ {8}- "(.+)"$/gm), ([, resource = ""]) => resource),
  );
}

it("the login of the example deployment lets exactly the public routes pass", () => {
  const rules = bypassed(readFileSync(CONFIGURATION, "utf8"));
  expect(rules).toEqual([`^/api/v[0-9]+${PUBLIC_PREFIX}/`]);
  const passing = new RegExp(rules.join("|"));
  for (const { path } of Object.values(routes))
    expect([path, passing.test(`${API_PREFIX}${path}`)]).toEqual([
      path,
      path.startsWith(`${PUBLIC_PREFIX}/`),
    ]);
  for (const other of [
    "/",
    `${API_PREFIX}/publicity`,
    `${API_PREFIX}/public`,
    `/x${API_PREFIX}/public/`,
    "/API/v1/public/",
  ])
    expect([other, passing.test(other)]).toEqual([other, false]);
});
