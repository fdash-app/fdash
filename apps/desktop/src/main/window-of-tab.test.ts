import { EventEmitter } from "node:events";
import { describe, expect, it } from "vitest";
import { bringToFront, goesWithMain } from "./window-of-tab.ts";

function windows(isDestroyed = false) {
  const main = new EventEmitter();
  const done: string[] = [];
  const tab = { isDestroyed: () => isDestroyed, close: () => void done.push("close") };
  goesWithMain(main, tab, () => done.push("let go"));
  return { main, done };
}

describe("the main window, asked for by another one", () => {
  const asked = (state: { readonly isMinimized: boolean; readonly isDestroyed: boolean }) => {
    const done: string[] = [];
    bringToFront({
      isDestroyed: () => state.isDestroyed,
      isMinimized: () => state.isMinimized,
      restore: () => void done.push("restore"),
      show: () => void done.push("show"),
      focus: () => void done.push("focus"),
    });
    return done;
  };

  it("comes to the front, also when it was minimised", () => {
    expect(asked({ isMinimized: false, isDestroyed: false })).toEqual(["show", "focus"]);
    expect(asked({ isMinimized: true, isDestroyed: false })).toEqual(["restore", "show", "focus"]);
  });

  it("is left alone when it is gone", () => {
    expect(asked({ isMinimized: true, isDestroyed: true })).toEqual([]);
  });
});

describe("a window with a tab", () => {
  it("closes with the main one, whatever its page says", () => {
    const { main, done } = windows();
    expect(done).toEqual([]);
    main.emit("closed");
    expect(done).toEqual(["let go", "close"]);
  });

  it("is left alone when it is gone already", () => {
    const { main, done } = windows(true);
    main.emit("closed");
    expect(done).not.toContain("close");
  });
});
