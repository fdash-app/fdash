// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { isEndLost, SELECTION_REGION, selectBetween } from "./selection-region.ts";
import { UiRoot } from "./ui-root.tsx";

afterEach(() => {
  vi.useRealTimers();
  getSelection()?.removeAllRanges();
  cleanup();
});

/** Which parts are selected in; what the browser then selects is tested in `*-select-all.spec.ts`. */
const current = () =>
  screen
    .getAllByRole("group")
    .filter((region) => region.hasAttribute("data-selecting"))
    .map((region) => region.getAttribute("aria-label"));
const hasCurrent = () => screen.getByTestId("ui-root").hasAttribute("data-has-selecting");

it("the region that was pressed or focused last is selected in, until something else is", () => {
  render(
    <UiRoot input="fine" theme="light">
      <button type="button">Path</button>
      <fieldset aria-label="Screen" {...SELECTION_REGION}>
        <button type="button">Next</button>
        <fieldset aria-label="Text" {...SELECTION_REGION}>
          <button type="button">Line</button>
        </fieldset>
      </fieldset>
    </UiRoot>,
  );
  const button = (name: string) => screen.getByRole("button", { name });
  expect(hasCurrent()).toBe(false);
  fireEvent.pointerDown(button("Line"));
  expect(current()).toEqual(["Text"]);
  expect(hasCurrent()).toBe(true);
  fireEvent.focusIn(button("Next"));
  expect(current()).toEqual(["Screen"]);
  fireEvent.pointerDown(button("Path"));
  expect(current()).toEqual([]);
  expect(hasCurrent()).toBe(false);
});

it.each([
  ["touch", "enclosed"],
  ["mouse", ""],
])("while a selection made by %s changes with nothing pressed its region is %j", (pointerType, held) => {
  vi.useFakeTimers();
  render(
    <UiRoot input="coarse" theme="light">
      <fieldset aria-label="Text" {...SELECTION_REGION}>
        some <b>words</b>
      </fieldset>
    </UiRoot>,
  );
  const text = screen.getByRole("group", { name: "Text" });
  const select = () => {
    getSelection()?.setBaseAndExtent(text, 0, text, getSelection()?.focusOffset === 1 ? 2 : 1);
    fireEvent(text.ownerDocument, new Event("selectionchange"));
  };
  fireEvent.pointerDown(text, { pointerType });
  select();
  fireEvent.pointerUp(text, { pointerType });
  expect(text.getAttribute("data-selecting")).toBe("");
  select();
  expect(text.getAttribute("data-selecting")).toBe(held);
  expect(text.hasAttribute("inputmode")).toBe(held !== "");
  // The handle rests.
  vi.advanceTimersByTime(500);
  expect(text.getAttribute("data-selecting")).toBe("");
  expect(text.hasAttribute("inputmode")).toBe(false);
  select();
  fireEvent.keyDown(text, { key: "a" });
  expect(text.getAttribute("data-selecting")).toBe("");
  // Another word is pressed long.
  fireEvent(text, new Event("selectstart", { bubbles: true }));
  fireEvent(text.ownerDocument, new Event("selectionchange"));
  expect(text.getAttribute("data-selecting")).toBe("");
});

/** Lines of 10 pixels in a region of 100. By a finger the third is marked up to one out of sight. */
function marked() {
  vi.useFakeTimers();
  render(<Lines />);
  const text = screen.getByRole("list");
  text.getBoundingClientRect = () => new DOMRect(0, 0, 100, 100);
  const lines = screen.getAllByRole("listitem");
  for (const [index, line] of lines.entries())
    line.getBoundingClientRect = () => new DOMRect(0, index * 10, 100, 10);
  const page = text.ownerDocument;
  /** As the browser does, which tells of it: `anchor` is the end that is not dragged. */
  const drag = (anchor: number, focus: number) => {
    getSelection()?.setBaseAndExtent(at(lines, anchor), 0, at(lines, focus), 0);
  };
  fireEvent.pointerDown(text, { pointerType: "touch" });
  drag(2, 40);
  fireEvent.pointerUp(text, { pointerType: "touch" });
  vi.advanceTimersByTime(1000);
  const ends = () => {
    const { anchorNode, focusNode } = getSelection() as Selection;
    return [anchorNode, focusNode].map((node) => lines.indexOf(node as HTMLElement)).sort((a, b) => a - b);
  };
  return { text, page, lines, drag, ends };
}

function at<T>(items: readonly T[], index: number): T {
  const item = items[index];
  if (item === undefined) throw new Error(`There is no ${String(index)}`);
  return item;
}

const Lines = () => (
  <UiRoot input="coarse" theme="light">
    <ul {...SELECTION_REGION}>
      {Array.from({ length: 50 }, (_, index) => (
        <li key={String(index)}>line {index}</li>
      ))}
    </ul>
  </UiRoot>
);

it("an end out of sight that the browser puts elsewhere comes back once the handle rests", () => {
  const { page, drag, ends } = marked();
  drag(0, 3);
  expect(isEndLost(page)).toBe(true);
  vi.advanceTimersByTime(1000);
  expect(isEndLost(page)).toBe(false);
  expect(ends()).toEqual([3, 40]);
});

it("the end that comes back is the one that is not dragged, so a handle that is still held moves the other", () => {
  const { lines, drag } = marked();
  drag(5, 1);
  vi.advanceTimersByTime(1000);
  const { anchorNode, focusNode } = getSelection() as Selection;
  expect([anchorNode, focusNode]).toEqual([at(lines, 40), at(lines, 1)]);
});

it("it comes back before the selection is copied, and before another region is selected in", () => {
  const { text, page, drag, ends } = marked();
  drag(0, 3);
  fireEvent.copy(text);
  expect(ends()).toEqual([3, 40]);
  drag(0, 5);
  expect(isEndLost(page)).toBe(true);
  fireEvent.focusIn(page.body);
  expect(isEndLost(page)).toBe(false);
  expect(ends()).toEqual([5, 40]);
});

it("ends in sight that the browser moves both stay where it moved them", () => {
  const { page, drag, ends } = marked();
  drag(2, 5);
  vi.advanceTimersByTime(1000);
  drag(1, 7);
  expect(isEndLost(page)).toBe(false);
  vi.advanceTimersByTime(1000);
  expect(ends()).toEqual([1, 7]);
});

it("a selection that begins anew has no lost end", () => {
  const { text, page, drag, ends } = marked();
  drag(0, 3);
  fireEvent(text, new Event("selectstart", { bubbles: true }));
  drag(0, 49);
  expect(isEndLost(page)).toBe(false);
  fireEvent.pointerDown(text, { pointerType: "touch" });
  expect(ends()).toEqual([0, 49]);
});

it("nothing is selected when the line of a lost end is gone", () => {
  const { page, lines, drag } = marked();
  drag(0, 3);
  vi.spyOn(at(lines, 40), "isConnected", "get").mockReturnValue(false);
  vi.advanceTimersByTime(1000);
  expect(isEndLost(page)).toBe(false);
  expect(getSelection()?.isCollapsed).toBe(true);
});

it("a selection set by fdash that changed nothing hides no change by the user", () => {
  const { text, page, lines, drag } = marked();
  drag(2, 5);
  vi.advanceTimersByTime(1000);
  // A browser tells of nothing then.
  const quiet = (event: Event) => event.stopImmediatePropagation();
  page.defaultView?.addEventListener("selectionchange", quiet, true);
  selectBetween(
    getSelection() as Selection,
    { node: at(lines, 2), offset: 0 },
    { node: at(lines, 5), offset: 0 },
  );
  page.defaultView?.removeEventListener("selectionchange", quiet, true);
  drag(2, 6);
  expect(text.getAttribute("data-selecting")).toBe("enclosed");
});

it("a lost end is known before the browser tells of the change", () => {
  const { page, lines, ends } = marked();
  const quiet = (event: Event) => event.stopImmediatePropagation();
  page.defaultView?.addEventListener("selectionchange", quiet, true);
  getSelection()?.setBaseAndExtent(at(lines, 0), 0, at(lines, 3), 0);
  expect(isEndLost(page)).toBe(true);
  page.defaultView?.removeEventListener("selectionchange", quiet, true);
  vi.advanceTimersByTime(1000);
  expect(ends()).toEqual([3, 40]);
});

it("a tap on what is selected, which only shows the handles again, begins nothing", () => {
  const { text, page, drag } = marked();
  fireEvent(text, new Event("selectstart", { bubbles: true }));
  fireEvent(page, new Event("selectionchange"));
  drag(0, 3);
  expect(isEndLost(page)).toBe(true);
});
