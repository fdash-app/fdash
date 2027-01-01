import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "./fixtures/test.ts";
import { WORK_ROOT } from "./fixtures/work-root.ts";
import { FdashApp } from "./pages/fdash-app.ts";

/**
 * The crumb of the folder shown drops the deeper folders from the path row (owner decision 2027-01-01,
 * brief 11.6).
 */

const TRAIL = ["Locations", "work", "up", "middle", "deep"];

test("the crumb of the folder shown drops the deeper crumbs, also as the second of a double click", async ({
  page,
}) => {
  mkdirSync(join(WORK_ROOT, "up", "middle", "deep"), { recursive: true });
  const app = new FdashApp(page);
  await app.open();
  await app.left.goTo("/work/up/middle/deep");
  await app.left.expectFolder("deep");
  await app.left.clickCrumb("middle");
  await app.left.expectFolder("middle");
  await app.left.expectTrail(TRAIL, "middle");
  await app.left.clickCrumb("middle");
  await app.left.expectTrail(TRAIL.slice(0, 4), "middle");
  await app.left.expectFocused();

  await app.left.doubleClickCrumb("up");
  await app.left.expectFolder("up");
  await app.left.expectTrail(TRAIL.slice(0, 3), "up");
});
