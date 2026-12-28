import type { WindowSignal } from "@fdash-app/web-core";
import { describe, expect, it } from "vitest";
import { fakeSignalWindow } from "../test-support/fake-signal-window.ts";
import { onWakeUp, onWindowSignal } from "./window-signals.ts";

/** `onWindowSignal` on a window the test drives, with what it reported. */
function fakeWindow(start: Parameters<typeof fakeSignalWindow>[0] = {}) {
  const window = fakeSignalWindow(start);
  const signals: WindowSignal[] = [];
  const stop = onWindowSignal((signal) => signals.push(signal), window.view);
  return { ...window, signals, stop };
}

describe("onWindowSignal", () => {
  it("reports the window losing and getting the focus, and being hidden and shown", () => {
    const { signals, send, show, stop } = fakeWindow();
    send("blur", false);
    show("hidden");
    show("visible");
    send("focus", true);
    expect(signals).toEqual(["blurred", "hidden", "shown", "focused"]);
    stop();
    send("blur", false);
    show("hidden");
    expect(signals).toHaveLength(4);
  });

  it("does not report a blur that only moved the focus into a frame of the page", () => {
    const { signals, send } = fakeWindow();
    send("blur", true);
    send("focus", true);
    expect(signals).toEqual(["focused"]);
  });

  it("reports at once a page that starts hidden and without the focus", () => {
    expect(fakeWindow({ focused: false, visibility: "hidden" }).signals).toEqual(["blurred", "hidden"]);
    expect(fakeWindow().signals).toEqual([]);
  });
});

describe("onWakeUp", () => {
  it("reports the network coming back and the page being shown, nothing else, until stopped", () => {
    const { view, send, show, online } = fakeSignalWindow({ focused: false, visibility: "hidden" });
    let woken = 0;
    const stop = onWakeUp(() => {
      woken += 1;
    }, view);
    send("focus", true);
    send("blur", false);
    expect(woken).toBe(0);
    online();
    expect(woken).toBe(1);
    show("visible");
    expect(woken).toBe(2);
    show("hidden");
    expect(woken).toBe(2);
    stop();
    online();
    show("visible");
    expect(woken).toBe(2);
  });
});
