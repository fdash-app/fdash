// @vitest-environment happy-dom
import { act, cleanup, createEvent, fireEvent, isInaccessible, render, screen } from "@testing-library/react";
import { createRef } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { TextEditArea, type TextEditAreaProps, type TextEditHandle } from "./text-edit-area.tsx";

afterEach(cleanup);

function draw(overrides: Pick<Partial<TextEditAreaProps>, "readOnly" | "found"> = {}) {
  const ref = createRef<TextEditHandle>();
  const given = {
    label: "Text of notes.txt",
    description: "Alt+F10 goes to the buttons.",
    initialText: "one\ntwo",
    wrap: true,
    onInput: vi.fn(),
    onUndo: vi.fn(),
    onRedo: vi.fn(),
    ...overrides,
  };
  const view = render(<TextEditArea {...given} ref={ref} />);
  const area = screen.getByRole<HTMLTextAreaElement>("textbox", { name: given.label });
  const handle = ref.current;
  if (handle === null) throw new Error("no handle");
  const write = (text: string) => {
    area.value = text;
    area.setSelectionRange(text.length, text.length);
    fireEvent.input(area);
  };
  return { ...given, ref, view, area, handle, write };
}

/** Two places of "one\ntwo", as a search found them. */
const PLACES = [
  { from: 0, to: 1 },
  { from: 5, to: 7 },
] as const;
const marked = (current?: 0 | 1) => ({
  places: PLACES,
  current: current === undefined ? undefined : PLACES[current],
});

describe("TextEditArea", () => {
  it("shows the text with the cursor at its start and says how it is left", () => {
    const { area } = draw();
    expect(area.value).toBe("one\ntwo");
    expect(area.selectionStart).toBe(0);
    expect(screen.getByRole("textbox", { description: "Alt+F10 goes to the buttons." })).toBe(area);
  });

  it("tells the whole text after an input, and again when the focus leaves", () => {
    const { area, onInput, write } = draw();
    write("one\ntwo3");
    expect(onInput).toHaveBeenLastCalledWith({ text: "one\ntwo3", caret: 8 });
    // A keyboard that says nothing of what it changed.
    area.value = "one\ntwo34";
    area.setSelectionRange(9, 9);
    fireEvent.blur(area);
    expect(onInput).toHaveBeenLastCalledWith({ text: "one\ntwo34", caret: 9 });
  });

  it("keeps what was typed when it is drawn again", () => {
    const { view, area, write, onInput, onUndo, onRedo } = draw();
    write("typed");
    view.rerender(
      <TextEditArea
        label="Other"
        description=""
        initialText="new"
        wrap={false}
        {...{ onInput, onUndo, onRedo }}
      />,
    );
    expect(area.value).toBe("typed");
  });

  it("marks what a search found, for the eyes only and for as long as it is told", () => {
    const { area, view, onInput, onUndo, onRedo } = draw({ found: marked(1) });
    const mark = () => screen.queryByTestId("text-edit-mark")?.textContent;
    const others = () => screen.queryAllByTestId("text-edit-match").map((other) => other.textContent);
    expect([mark(), others()]).toEqual(["wo", ["o"]]);
    expect(isInaccessible(screen.getByTestId("text-edit-mark"))).toBe(true);
    const props = { label: "Text", description: "", initialText: "", wrap: true, onInput, onUndo, onRedo };
    view.rerender(<TextEditArea {...props} found={marked()} />);
    expect([mark(), others()]).toEqual([undefined, ["o", "wo"]]);
    view.rerender(<TextEditArea {...props} />);
    expect([mark(), others()]).toEqual([undefined, []]);
    expect(area.value).toBe("one\ntwo");
  });

  it("draws a long change as a new style each time, or the browser takes seconds for its lines", () => {
    const { area, handle } = draw();
    const drawing = () => area.style.getPropertyValue("--drawing");
    const seen = [drawing()];
    for (const text of ["x\n".repeat(500), "one\ntwo"]) {
      handle.show(text, { from: 0, to: 0 });
      expect(area.value).toBe(text);
      seen.push(drawing());
    }
    expect(new Set(seen).size).toBe(3);
  });

  it("writes a tab with Tab, and leaves Shift+Tab to the browser", () => {
    const { area, onInput } = draw();
    area.setSelectionRange(0, 3);
    expect(fireEvent.keyDown(area, { key: "Tab" })).toBe(false);
    expect(area.value).toBe("\t\ntwo");
    expect(onInput).toHaveBeenLastCalledWith({ text: "\t\ntwo", caret: 1 });
    expect(fireEvent.keyDown(area, { key: "Tab", shiftKey: true })).toBe(true);
    expect(area.value).toBe("\t\ntwo");
  });

  it("asks to undo and to redo, by the keys of every keyboard and by the menu of the browser", () => {
    const { area, onUndo, onRedo } = draw();
    const press = (key: string, code: string, held: object) =>
      fireEvent.keyDown(area, { key, code, ...held });
    // Where Y stands on an English keyboard, and a Cyrillic one.
    expect(press("z", "KeyY", { ctrlKey: true })).toBe(false);
    expect(press("я", "KeyZ", { ctrlKey: true })).toBe(false);
    press("z", "KeyZ", { metaKey: true });
    expect(onUndo).toHaveBeenCalledTimes(3);
    press("y", "KeyZ", { ctrlKey: true });
    press("Z", "KeyZ", { ctrlKey: true, shiftKey: true });
    expect(onRedo).toHaveBeenCalledTimes(2);
    // AltGr writes a letter with these.
    expect(press("z", "KeyZ", { ctrlKey: true, altKey: true })).toBe(true);
    for (const inputType of ["historyUndo", "historyRedo"]) {
      const event = createEvent(
        "beforeinput",
        area,
        { cancelable: true, inputType },
        { EventType: "InputEvent" },
      );
      fireEvent(area, event);
      expect(event.defaultPrevented).toBe(true);
    }
    expect([onUndo.mock.calls.length, onRedo.mock.calls.length]).toEqual([4, 3]);
  });

  it("changes nothing when it is only read", () => {
    const { area, onUndo } = draw({ readOnly: true });
    expect(fireEvent.keyDown(area, { key: "Tab" })).toBe(true);
    fireEvent.keyDown(area, { key: "z", code: "KeyZ", ctrlKey: true });
    expect(area.value).toBe("one\ntwo");
    expect(onUndo).not.toHaveBeenCalled();
  });

  it("shows another text with its selection and tells nothing of it", () => {
    const { area, handle, onInput } = draw();
    act(() => handle.show("one and\ntwo", { from: 3, to: 7 }));
    expect(area.value).toBe("one and\ntwo");
    expect(handle.selection()).toEqual({ from: 3, to: 7 });
    act(() => handle.show("", { from: 0, to: 0 }));
    expect(area.value).toBe("");
    expect(onInput).not.toHaveBeenCalled();
  });

  it("does not change the text under letters that are being composed", async () => {
    const { area, handle, onInput, write } = draw();
    const told: string[] = [];
    onInput.mockImplementation(({ text }: { text: string }) => void told.push(text));
    fireEvent.compositionStart(area);
    write("k");
    expect(onInput).toHaveBeenLastCalledWith({ text: "k", caret: 1, composition: 1 });
    const undo = vi.fn(() => handle.show("", { from: 0, to: 0 }));
    handle.whenComposed(undo);
    expect(undo).not.toHaveBeenCalled();
    area.value = "kaz";
    fireEvent.compositionEnd(area);
    await vi.waitFor(() => expect(undo).toHaveBeenCalledTimes(1));
    // The letters were told before they were undone.
    expect(told).toContain("kaz");
    expect(area.value).toBe("");
    fireEvent.compositionStart(area);
    write("m");
    expect(onInput).toHaveBeenLastCalledWith({ text: "m", caret: 1, composition: 2 });
    fireEvent.compositionEnd(area);
    const now = vi.fn();
    handle.whenComposed(now);
    expect(now).toHaveBeenCalledTimes(1);
  });
});
