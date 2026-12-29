// @vitest-environment happy-dom
import { cleanup, render } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { OwnTextSource } from "../../infrastructure/text-logic/own-text-source.ts";
import { TextLogic } from "../../infrastructure/text-logic/text-logic.ts";
import { FakeTextLogic } from "../../test-support/fake-text-logic.ts";
import { TextDrawing } from "./text-drawing.ts";
import { TextSession } from "./text-session.ts";

afterEach(cleanup);

it("a block that comes while a handle is dragged leaves the selection as the user made it last", async () => {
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
  const detach = drawing.attach(scroller, { onPlace: vi.fn(), onBroken: vi.fn() });
  const [first, last] = [...scroller.querySelectorAll("pre > div > div")].map(({ firstChild }) => firstChild);
  if (!first || !last) throw new Error("No lines were drawn");
  const selection = scroller.ownerDocument.getSelection();
  const ends = () => [
    selection?.anchorNode,
    selection?.anchorOffset,
    selection?.focusNode,
    selection?.focusOffset,
  ];

  // From its last end up, as by the first handle.
  selection?.setBaseAndExtent(last, 3, last, 1);
  drawing.tellSelected();
  selection?.setBaseAndExtent(last, 3, first, 2);
  // The browser did not tell of it yet.
  logic.view = { ...logic.view, blocks: [{ id: 0, before: 0 }, ...logic.view.blocks] };
  session.tell({ tell: "retry" });

  expect(ends()).toEqual([last, 3, first, 2]);
  expect(logic.told.slice(-2)).toEqual([
    {
      tell: "selected",
      span: { from: { block: 1, line: 0, unit: 2 }, to: { block: 1, line: 1, unit: 3 } },
    },
    { tell: "retry" },
  ]);
  detach();
});
