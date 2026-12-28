import type { ScreenElement } from "@fdash-app/contracts";
import { expect, it } from "vitest";
import { placeInBar } from "./place-in-bar.ts";

const button = (more: object): ScreenElement => ({ type: "button", id: "b", label: "Help", ...more });

it("is what the author says", () => {
  expect(placeInBar(button({ inBar: "always" }))).toBe("always");
  expect(placeInBar(button({ inBar: "never" }))).toBe("never");
  expect(placeInBar(button({}))).toBeUndefined();
  expect(placeInBar({ type: "spacer", id: "s" })).toBeUndefined();
});
