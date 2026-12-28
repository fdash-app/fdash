import { describe, expect, it } from "vitest";
import { connect } from "./frame-page.ts";
import type { FrameKeyEvent, FrameMessageEvent, FrameWindow } from "./frame-window.ts";
import { showShortcut } from "./page-shortcuts.ts";

const INIT = {
  ...{
    type: "init",
    protocolVersion: 2,
    token: "page-token-0123456789abcdef",
    pluginId: "acme",
    slot: "tab",
  },
  ...{ theme: {}, locale: "en", appKeys: ["F5", "Escape"] },
};
const NO_MODIFIERS = { ctrlKey: false, altKey: false, shiftKey: false, metaKey: false };

/** What has the focus, for the selectors that the SDK asks with. */
const focusOn = (tag: string) => ({ closest: (selector: string) => (selector.includes(tag) ? {} : null) });

/** A page with these shortcuts, and what its browser would do with a press. */
async function pageWith(shortcuts?: Record<string, string[]>) {
  const sent: { readonly type: string }[] = [];
  const parent = { postMessage: (message: { type: string }) => sent.push(message) };
  let hear: (event: FrameMessageEvent) => void = () => undefined;
  let onKey: (event: FrameKeyEvent) => void = () => undefined;
  const view: FrameWindow = {
    parent,
    addEventListener: (type: string, listener: never) => {
      if (type === "message") hear = listener;
      if (type === "keydown") onKey = listener;
    },
    document: { documentElement: { style: { setProperty: () => undefined } } },
  };
  const connecting = connect(view);
  const tell = (data: object) => hear({ data, source: parent });
  tell({ ...INIT, ...(shortcuts === undefined ? {} : { shortcuts }) });
  const page = await connecting;
  const press = (
    code: string,
    key: string,
    more: Partial<FrameKeyEvent> = {},
  ): "taken" | "fdash's" | "left" => {
    const before = sent.length;
    let [isPrevented, isStopped] = [false, false];
    const preventDefault = () => {
      isPrevented = true;
    };
    const stopImmediatePropagation = () => {
      isStopped = true;
    };
    onKey({ code, key, ...NO_MODIFIERS, ...more, preventDefault, stopImmediatePropagation });
    if (sent.length > before) return "fdash's";
    expect(isStopped).toBe(isPrevented);
    return isPrevented ? "taken" : "left";
  };
  const change = (keys: Record<string, string[]>) =>
    tell({ type: "context.changed", locale: "en", appKeys: INIT.appKeys, shortcuts: keys });
  return { page, press, change };
}

describe("the shortcuts of a page", () => {
  it("leave a field what it types and edits with", async () => {
    const { page, press } = await pageWith({ next: ["N"], find: ["Ctrl+F"], all: ["Ctrl+A"] });
    const heard: string[] = [];
    for (const name of ["next", "find", "all", "undo"]) page.onShortcut(name, () => heard.push(name));
    const pressAll = (target?: unknown) => {
      press("KeyN", "n", { target });
      for (const [code, key] of [
        ["KeyF", "f"],
        ["KeyA", "a"],
        ["KeyZ", "z"],
      ] as const)
        press(code, key, { ctrlKey: true, target });
      return heard.splice(0);
    };
    expect(pressAll(focusOn("textarea"))).toEqual(["find"]);
    expect(pressAll(focusOn("button"))).toEqual(["next", "find", "all", "undo"]);
    expect(pressAll()).toEqual(["next", "find", "all", "undo"]);
  });

  it("go before fdash's keys, and go on when the page has nothing to do for them", async () => {
    const { page, press } = await pageWith({ again: ["F5"], sign: ["+"] });
    expect(press("F5", "F5")).toBe("fdash's");
    let isUsed = true;
    page.onShortcut("again", () => isUsed);
    expect(press("F5", "F5")).toBe("taken");
    isUsed = false;
    expect(press("F5", "F5")).toBe("fdash's");
    page.onShortcut("sign", () => undefined);
    // On a Czech keyboard, on a US one with Shift, and beside the digits.
    expect(press("Digit1", "+")).toBe("taken");
    expect(press("Equal", "+", { shiftKey: true })).toBe("taken");
    expect(press("NumpadAdd", "+")).toBe("taken");
    expect(press("Equal", "=")).toBe("left");
    expect(press("KeyZ", "z", { ctrlKey: true })).toBe("left");
  });

  it("take the Enter of the keypad for Enter, and leave `done` what the page has nothing to do for", async () => {
    const { page, press } = await pageWith({ previous: ["Shift+Enter"], all: ["Ctrl+Enter"] });
    const heard: string[] = [];
    for (const name of ["previous", "done"]) page.onShortcut(name, () => heard.push(name));
    press("NumpadEnter", "Enter", { shiftKey: true });
    press("Enter", "Enter", { ctrlKey: true });
    page.onShortcut("all", () => heard.push("all"));
    press("NumpadEnter", "Enter", { ctrlKey: true });
    expect(heard).toEqual(["previous", "done", "all"]);
  });

  it("are not for a menu that is open, nor for letters that are being put together", async () => {
    const { page, press } = await pageWith({ next: ["N"] });
    page.onShortcut("next", () => undefined);
    expect(press("KeyN", "n", { target: focusOn("button") })).toBe("taken");
    expect(press("KeyN", "n", { target: focusOn("[role=menu]") })).toBe("left");
    expect(press("KeyN", "n", { isComposing: true })).toBe("left");
  });

  it("show the keys they have now at their buttons", async () => {
    const { page, press, change } = await pageWith({ zoomIn: ["+", "="], turn: [] });
    const attributes = new Map<string, string>();
    const button = {
      title: "Zoom in",
      setAttribute: (name: string, value: string) => void attributes.set(name, value),
      removeAttribute: (name: string) => void attributes.delete(name),
    };
    showShortcut(page, button, "zoomIn");
    expect(button.title).toBe("Zoom in (+)");
    expect(attributes.get("aria-keyshortcuts")).toBe("Plus =");
    page.onShortcut("turn", () => undefined);
    change({ zoomIn: [], turn: ["F8"] });
    expect(button.title).toBe("Zoom in");
    expect(attributes.size).toBe(0);
    expect(press("F8", "F8")).toBe("taken");
    expect(page.shortcut("turn")).toEqual({ text: "F8", aria: "F8" });
    expect(page.shortcut("undo").text).toBe("Ctrl+Z");
  });

  it("have names that the manifest has", async () => {
    const { page } = await pageWith();
    expect(() => page.onShortcut("find", () => undefined)).toThrow('The manifest names no shortcut "find"');
    expect(() => page.shortcut("find")).toThrow("no shortcut");
  });
});
