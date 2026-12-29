// @vitest-environment happy-dom
import { cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { OwnTextSource } from "../../infrastructure/text-logic/own-text-source.ts";
import { TextLogic } from "../../infrastructure/text-logic/text-logic.ts";
import { FakeTextLogic } from "../../test-support/fake-text-logic.ts";
import { TextDrawing } from "./text-drawing.ts";
import { TextSession } from "./text-session.ts";

/** Two lines are drawn, "one" and "two". The browser tells of no selection by itself here. */
async function drawn() {
  const logics = FakeTextLogic.install();
  const session = new TextSession(await TextLogic.start(), {
    path: null,
    source: (answers) => new OwnTextSource({ text: "", ...answers }),
    byte: 0,
    options: { wordWrap: false, lineNumbers: false },
    encoding: null,
  });
  const [logic] = logics;
  if (logic === undefined) throw new Error("No logic was started");
  const { container: scroller } = render(null);
  const drawing = new TextDrawing(session);
  const attach = () => drawing.attach(scroller, { onPlace: vi.fn(), onBroken: vi.fn() });
  const detach = attach();
  const selection = scroller.ownerDocument.getSelection();
  if (selection === null) throw new Error("Nothing can be selected");
  const line = (index: number): Node => {
    const text = scroller.querySelectorAll("pre > div > div")[index]?.firstChild;
    if (!text) throw new Error(`Line ${String(index)} is not drawn`);
    return text;
  };
  const ends = () => [
    selection.anchorNode,
    selection.anchorOffset,
    selection.focusNode,
    selection.focusOffset,
  ];
  const load = (...ids: number[]) => {
    logic.view = { ...logic.view, blocks: ids.map((id) => ({ id, before: 0 })) };
  };
  return { session, logic, drawing, scroller, attach, detach, selection, line, ends, load };
}

describe("TextDrawing", () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => {
    vi.useRealTimers();
    cleanup();
  });

  it.each(["something is told", "it goes on by itself"])(
    "a block that comes while a handle is dragged leaves the selection as the user made it last, when %s",
    async (how) => {
      const { session, logic, drawing, selection, line, ends, load } = await drawn();
      const [first, last] = [line(0), line(1)];
      // From its last end up, as by the first handle.
      selection.setBaseAndExtent(last, 3, last, 1);
      logic.view = { ...logic.view, wake: logic.now + 500 };
      drawing.tellSelected();
      logic.view = { ...logic.view, wake: null };
      selection.setBaseAndExtent(last, 3, first, 2);
      // The browser did not tell of it yet.
      load(0, 1);
      if (how === "something is told") session.tell({ tell: "retry" });
      else vi.advanceTimersByTime(500);
      expect(ends()).toEqual([last, 3, first, 2]);
      expect(logic.told.filter(({ tell }) => tell !== "seen" && tell !== "retry").at(-1)).toEqual({
        tell: "selected",
        span: { from: { block: 1, line: 0, unit: 2 }, to: { block: 1, line: 1, unit: 3 } },
      });
    },
  );

  it("a selection made from the bottom up is still one when its lines are made anew", async () => {
    const { session, logic, drawing, selection, line, ends, load } = await drawn();
    selection.setBaseAndExtent(line(1), 3, line(0), 2);
    drawing.tellSelected();
    load(2);
    const selected = { from: { block: 2, line: 0, unit: 2 }, to: { block: 2, line: 1, unit: 3 } };
    logic.view = { ...logic.view, selected };
    session.tell({ tell: "retry" });
    expect(ends()).toEqual([line(1), 3, line(0), 2]);
  });

  it("a block that comes before the browser tells of its Select all does not make it a selection of some lines", async () => {
    const { session, logic, drawing, selection, line, load } = await drawn();
    drawing.selecting(true);
    selection.setBaseAndExtent(line(0), 0, line(1), 3);
    load(1, 2);
    session.tell({ tell: "retry" });
    drawing.tellSelected();
    const told = logic.told.filter(({ tell }) => tell === "key" || tell === "selected");
    expect(told).toEqual([{ tell: "key", chord: "Ctrl+A" }]);
  });

  it("a text that is shown again has its selection again", async () => {
    const { logic, drawing, attach, detach, selection, line, ends } = await drawn();
    selection.setBaseAndExtent(line(0), 1, line(1), 2);
    drawing.tellSelected();
    const { selected } = logic.view;
    detach();
    // As browsers do when what is selected goes.
    selection.removeAllRanges();
    attach();
    expect(ends()).toEqual([line(0), 1, line(1), 2]);
    drawing.tellSelected();
    expect(logic.view.selected).toEqual(selected);
  });

  it.each(["input", "textarea", "div"])(
    "a text that is shown again leaves the caret in a field (%s)",
    async (name) => {
      const { logic, drawing, scroller, attach, detach, selection, line } = await drawn();
      selection.setBaseAndExtent(line(0), 1, line(1), 2);
      drawing.tellSelected();
      detach();
      selection.removeAllRanges();
      const field = scroller.ownerDocument.createElement(name);
      if (name === "div") Object.assign(field, { contentEditable: "true", tabIndex: 0 });
      scroller.before(field);
      field.focus();
      attach();
      expect(selection.rangeCount).toBe(0);
      expect(logic.view.selected).toBeNull();
      field.remove();
    },
  );

  it("a text that is shown again with other lines leaves what is selected elsewhere", async () => {
    const { logic, drawing, scroller, attach, detach, selection, line, ends, load } = await drawn();
    selection.setBaseAndExtent(line(0), 1, line(1), 2);
    drawing.tellSelected();
    detach();
    const other = scroller.ownerDocument.createElement("p");
    other.textContent = "elsewhere";
    scroller.before(other);
    selection.setBaseAndExtent(other, 0, other, 1);
    load(0, 1);
    attach();
    expect(ends()).toEqual([other, 0, other, 1]);
    expect(logic.view.selected).toBeNull();
    selection.removeAllRanges();
    other.remove();
  });
});
