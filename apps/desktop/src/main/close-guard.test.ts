import { EventEmitter } from "node:events";
import { describe, expect, it, vi } from "vitest";
import { guardClosing } from "./close-guard.ts";

/** A window whose page always wants to stay, and the answers to its questions in the order they were asked. */
function heldWindow() {
  const webContents = new EventEmitter();
  let isOpen = true;
  /** Whether the page has to go. */
  const unload = () => {
    let isForced = false;
    webContents.emit("will-prevent-unload", { preventDefault: () => (isForced = true) });
    return isForced;
  };
  const window = Object.assign(new EventEmitter(), {
    webContents,
    isDestroyed: () => !isOpen,
    close: () => {
      window.emit("close");
      if (unload()) isOpen = false;
    },
  });
  const answers: ((isAgreed: boolean) => void)[] = [];
  const ask = vi.fn(() => new Promise<boolean>((resolve) => answers.push(resolve)));
  const letGo = guardClosing(window, ask);
  const answer = async (isAgreed: boolean) => {
    answers.shift()?.(isAgreed);
    await new Promise((resolve) => setImmediate(resolve));
  };
  return { window, ask, answer, letGo, reload: unload, destroy: () => (isOpen = false) };
}

describe("a window whose page wants to stay", () => {
  it("asks once, however often the user closes it, and stays when they say so", async () => {
    const { window, ask, answer } = heldWindow();
    window.close();
    window.close();
    expect(ask).toHaveBeenCalledOnce();
    await answer(false);
    expect(window.isDestroyed()).toBe(false);
    window.close();
    expect(ask).toHaveBeenCalledTimes(2);
  });

  it("closes in spite of its page when the user says so", async () => {
    const { window, ask, answer } = heldWindow();
    window.close();
    expect(window.isDestroyed()).toBe(false);
    await answer(true);
    expect(window.isDestroyed()).toBe(true);
    expect(ask).toHaveBeenCalledOnce();
  });

  it("asks nothing when the page only refused to be loaded again, also after a question", async () => {
    const { window, ask, answer, reload } = heldWindow();
    expect(reload()).toBe(false);
    expect(ask).not.toHaveBeenCalled();
    window.close();
    await answer(false);
    expect(reload()).toBe(false);
    expect(ask).toHaveBeenCalledOnce();
  });

  it("goes without a question when the app or the Windows session ends", () => {
    const quit = heldWindow();
    quit.letGo();
    quit.window.close();
    const ended = heldWindow();
    ended.window.close();
    ended.window.emit("session-end");
    ended.window.close();
    expect([quit.window.isDestroyed(), ended.window.isDestroyed()]).toEqual([true, true]);
    expect([quit.ask.mock.calls.length, ended.ask.mock.calls.length]).toEqual([0, 1]);
  });

  it("leaves a window alone that is gone when the answer comes", async () => {
    const { window, answer, destroy } = heldWindow();
    const close = vi.spyOn(window, "close");
    window.close();
    destroy();
    await answer(true);
    expect(close).toHaveBeenCalledOnce();
  });
});
