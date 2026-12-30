import type { ScreenElement, ScreenTextEditNews } from "@fdash-app/contracts";
import { expect, it } from "vitest";
import { elementOf, type ScreenDescription } from "./description.ts";
import { usefulActs, withTextActs } from "./text-acts.ts";

const ACTS = ["save", "undo", "redo", "toUtf8", "findNext"] as const;
const TEXT: ScreenElement = {
  type: "textEdit",
  id: "text",
  label: "Text",
  view: 1,
  path: { rootId: "a", segments: ["b"] },
};
const screenOf = (...elements: ScreenElement[]): ScreenDescription => ({
  version: 1,
  elements: new Map(elements.map((element) => [element.id, element])),
  rows: new Map(),
});
const buttons = ACTS.map(
  (act) => ({ type: "button", id: act, label: act, act: { view: 1, do: act } }) as const,
);
const facts = { state: "editing", encoding: "utf-8", lineEnd: "lf", line: 1, column: 1, size: 0 } as const;
const enabled = (screen: ScreenDescription) =>
  ACTS.filter((act) => elementOf(screen, act, "button")?.disabled !== true);
const after = (news?: ScreenTextEditNews) =>
  enabled(withTextActs(screenOf(TEXT, ...buttons), { 1: usefulActs(news) }));

it("leaves on what does something with the text now", () => {
  expect(after({ ...facts, isChanged: true, canUndo: true })).toEqual(["save", "undo", "findNext"]);
  expect(after({ ...facts, canRedo: true, encoding: "windows-1250" })).toEqual([
    "redo",
    "toUtf8",
    "findNext",
  ]);
});

it("offers nothing that edits while the text is only read or not there yet", () => {
  expect(after()).toEqual(["findNext"]);
  expect(after({ ...facts, state: "elsewhere", encoding: "windows-1250" })).toEqual(["findNext"]);
  expect(after({ state: "tooLarge" })).toEqual(["findNext"]);
});

it("leaves alone what is of a text that the screen does not show, and what the plugin disabled", () => {
  const screen = screenOf(...buttons);
  expect(withTextActs(screen, {})).toBe(screen);
  const isOff = screenOf(TEXT, {
    type: "button",
    id: "save",
    label: "Save",
    act: { view: 1, do: "save" },
    disabled: true,
  });
  expect(enabled(withTextActs(isOff, { 1: ["save"] }))).not.toContain("save");
});
