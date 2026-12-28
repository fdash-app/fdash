// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { Splitter } from "./splitter.tsx";

afterEach(cleanup);

const AT = { left: 0, right: 0, top: 0, bottom: 0 };

/** Between two areas; the first begins at 100, and both have 400 together. */
function renderSplitter(log: string[], direction?: "across" | "down") {
  const boxed = (from: number, to: number) => (element: HTMLElement | null) => {
    if (element === null) return;
    const box = { ...AT, left: from, right: to, top: from, bottom: to };
    element.getBoundingClientRect = () => box as DOMRect;
  };
  render(
    <div>
      <div ref={boxed(100, 300)} />
      <Splitter
        {...(direction === undefined ? {} : { direction })}
        label="Panel width"
        value={60.4}
        min={20}
        max={80}
        valueText="60 : 40"
        onDrag={(offset, width) => log.push(`drag ${offset}/${width}`)}
        onDragEnd={() => log.push("end")}
        onKey={(key) => log.push(key)}
        onReset={() => log.push("reset")}
      />
      <div ref={boxed(300, 500)} />
    </div>,
  );
  return screen.getByRole("separator", { name: "Panel width" });
}

describe("Splitter", () => {
  it("is a focusable vertical separator with the left share as its value", () => {
    const splitter = renderSplitter([]);
    expect(splitter.getAttribute("aria-orientation")).toBe("vertical");
    expect(splitter.getAttribute("aria-valuenow")).toBe("60");
    expect(splitter.getAttribute("aria-valuemin")).toBe("20");
    expect(splitter.getAttribute("aria-valuemax")).toBe("80");
    expect(splitter.getAttribute("aria-valuetext")).toBe("60 : 40");
    expect(splitter.getAttribute("tabindex")).toBe("0");
  });

  it("reports the arrows, Home, End and Enter, and nothing else", () => {
    const log: string[] = [];
    const splitter = renderSplitter(log);
    for (const key of ["ArrowLeft", "ArrowRight", "Home", "End", "Enter", "ArrowUp", "a"]) {
      fireEvent.keyDown(splitter, { key });
    }
    expect(log).toEqual(["less", "more", "home", "end", "reset"]);
  });

  it("reports the pointer while dragging, shows the ratio tip, and resets on double click", () => {
    const log: string[] = [];
    const splitter = renderSplitter(log);
    fireEvent.pointerMove(splitter, { clientX: 300 });
    expect(log).toEqual([]);
    fireEvent.pointerDown(splitter, { button: 0, pointerId: 1 });
    expect(splitter.textContent).toBe("60 : 40");
    expect(splitter.getAttribute("data-dragging")).toBe("");
    fireEvent.pointerMove(splitter, { clientX: 300 });
    fireEvent.pointerUp(splitter, { pointerId: 1 });
    expect(splitter.textContent).toBe("");
    fireEvent.doubleClick(splitter);
    expect(log).toEqual(["drag 200/400", "end", "reset"]);
  });

  it("stands between areas below each other with the arrows up and down", () => {
    const log: string[] = [];
    const splitter = renderSplitter(log, "down");
    expect(splitter.getAttribute("aria-orientation")).toBe("horizontal");
    for (const key of ["ArrowUp", "ArrowDown", "ArrowLeft"]) fireEvent.keyDown(splitter, { key });
    fireEvent.pointerDown(splitter, { button: 0, pointerId: 1 });
    fireEvent.pointerMove(splitter, { clientX: 5, clientY: 250 });
    expect(log).toEqual(["less", "more", "drag 150/400"]);
  });

  it("ignores the right and middle buttons", () => {
    const log: string[] = [];
    const splitter = renderSplitter(log);
    fireEvent.pointerDown(splitter, { button: 2, pointerId: 1 });
    fireEvent.pointerMove(splitter, { clientX: 300 });
    fireEvent.pointerUp(splitter, { pointerId: 1 });
    expect(log).toEqual([]);
  });
});
