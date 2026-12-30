import type { ScreenElement } from "@fdash-app/contracts";
import { expect, it } from "vitest";
import { structureProblem } from "./structure.ts";

const textView = (id: string, view: number): ScreenElement => ({
  type: "textView",
  id,
  label: id,
  view,
  source: { from: "own", text: "" },
});
const problemOf = (...elements: ScreenElement[]) =>
  structureProblem({ elements: new Map(elements.map((element) => [element.id, element])) });

it("refuses two elements with one view of a text, unless they are never drawn together", () => {
  const root: ScreenElement = { type: "screen", id: "root", children: ["a", "b"] };
  expect(problemOf(root, textView("a", 1), textView("b", 2))).toBeUndefined();
  expect(problemOf(root, textView("a", 1), textView("b", 1))).toContain("textView 1");
  const edited: ScreenElement = {
    type: "textEdit",
    id: "b",
    label: "b",
    view: 1,
    path: { rootId: "media", segments: ["b"] },
  };
  expect(problemOf(root, textView("a", 1), edited)).toContain("textView 1");
  const byRoom: ScreenElement = { type: "byRoom", id: "room", wide: ["a"], narrow: ["b"] };
  const only: ScreenElement = { type: "screen", id: "root", children: ["room"] };
  expect(problemOf(only, byRoom, textView("a", 1), textView("b", 1))).toBeUndefined();
});
