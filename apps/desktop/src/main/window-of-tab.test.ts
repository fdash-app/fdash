import { EventEmitter } from "node:events";
import { describe, expect, it } from "vitest";
import { goesWithMain } from "./window-of-tab.ts";

function windows(isDestroyed = false) {
  const main = new EventEmitter();
  const done: string[] = [];
  const tab = { isDestroyed: () => isDestroyed, close: () => void done.push("close") };
  goesWithMain(main, tab, () => done.push("let go"));
  return { main, done };
}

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
