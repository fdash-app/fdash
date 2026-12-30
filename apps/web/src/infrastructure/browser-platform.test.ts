// @vitest-environment happy-dom
import type { KeyEventLike } from "@fdash-app/web-core";
import { afterEach, describe, expect, it, vi } from "vitest";
import { browserPlatform } from "./browser-platform.ts";

describe("a connection to load nothing ahead on", () => {
  afterEach(() => vi.unstubAllGlobals());

  it.each([
    [undefined, false],
    [{ effectiveType: "4g" }, false],
    [{ saveData: true, effectiveType: "4g" }, true],
    [{ effectiveType: "3g" }, true],
    [{ effectiveType: "2g" }, true],
    [{ effectiveType: "slow-2g" }, true],
  ])("%o: %s", (connection, saves) => {
    vi.stubGlobal("navigator", { connection });
    expect(browserPlatform.savesData()).toBe(saves);
  });
});

describe("a key press", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    document.body.replaceChildren();
  });

  /** What the app is told of a press in `target`. */
  function told(target: HTMLElement): KeyEventLike | undefined {
    let heard: KeyEventLike | undefined;
    const stop = browserPlatform.onKeyDown((event) => {
      heard = event;
    });
    target.dispatchEvent(new KeyboardEvent("keydown", { key: "a", code: "KeyA", bubbles: true }));
    stop();
    return heard;
  }

  function areaIn(parent: HTMLElement, isEdited: boolean): HTMLElement {
    const area = document.createElement("textarea");
    // What `TEXT_EDIT_SELECTOR` of ui-kit selects.
    if (isEdited) area.setAttribute("data-text-edit", "");
    document.body.append(parent);
    parent.append(area);
    return area;
  }

  it("says whether it was in a text that is edited, a field or a dialog over both", () => {
    const dialog = document.createElement("div");
    dialog.role = "dialog";
    expect(told(areaIn(document.createElement("main"), true))?.focus).toBe("edit");
    expect(told(areaIn(document.createElement("main"), false))?.focus).toBe("text");
    expect(told(areaIn(dialog, true))?.focus).toBe("dialog");
  });

  it.each([
    ["Win32", false],
    ["Linux x86_64", false],
    ["MacIntel", true],
    ["iPhone", true],
  ])("knows that Alt writes letters on the keyboards of Apple: %s", (platform, writes) => {
    vi.stubGlobal("navigator", { platform });
    expect(told(areaIn(document.createElement("main"), true))?.altWrites).toBe(writes);
  });
});
