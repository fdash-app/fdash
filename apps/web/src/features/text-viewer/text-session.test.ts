import type { TextOptionDto } from "@fdash-app/contracts";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { OwnTextSource } from "../../infrastructure/text-logic/own-text-source.ts";
import { TextLogic } from "../../infrastructure/text-logic/text-logic.ts";
import { EMPTY_VIEW, FakeTextLogic } from "../../test-support/fake-text-logic.ts";
import { TextSession } from "./text-session.ts";

async function started() {
  const logics = FakeTextLogic.install();
  const session = new TextSession(await TextLogic.start(), {
    path: { rootId: "work", segments: ["a.txt"] },
    source: (answers) => new OwnTextSource({ text: "", ...answers }),
    hasPanels: true,
    byte: 7,
    options: { wordWrap: true, lineNumbers: false },
  });
  const owner = {
    onToggle: vi.fn<(option: TextOptionDto) => void>(),
    onPlace: vi.fn<(byte: number) => void>(),
    onBroken: vi.fn<(error: unknown) => void>(),
  };
  const [logic] = logics;
  if (logic === undefined) throw new Error("No logic was started");
  return { session, owner, logic, told: () => logic.told.map(({ tell }) => tell) };
}

describe("TextSession", () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());

  it("draws and does what follows of everything it tells", async () => {
    const { session, owner, logic } = await started();
    const drawn = vi.fn();
    session.subscribe(drawn);
    session.resume(owner);
    drawn.mockClear();
    logic.view = { ...EMPTY_VIEW, byte: 9, asks: [{ ask: "toggle", option: "wordWrap" }] };
    session.tell({ tell: "tool", tool: "wrap" });
    expect(drawn).toHaveBeenCalledTimes(1);
    expect(session.view().byte).toBe(9);
    expect(owner.onPlace).toHaveBeenCalledWith(9);
    expect(owner.onToggle).toHaveBeenCalledWith("wordWrap");
  });

  it("ends when the logic asks for something it does not know", async () => {
    const { session, owner, logic } = await started();
    session.resume(owner);
    logic.view = { ...EMPTY_VIEW, asks: [{ ask: "print" } as never] };
    session.tell({ tell: "tool", tool: "wrap" });
    expect(String(owner.onBroken.mock.calls[0]?.[0])).toContain(`{"ask":"print"}`);
    expect(owner.onToggle).not.toHaveBeenCalled();
    expect(session.isEnded).toBe(true);
  });

  it("goes on by itself when the logic wants to", async () => {
    const { session, owner, logic } = await started();
    logic.view = { ...EMPTY_VIEW, wake: logic.now + 500 };
    session.resume(owner);
    const drawn = vi.fn();
    session.subscribe(drawn);
    vi.advanceTimersByTime(499);
    expect(drawn).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(drawn).toHaveBeenCalledTimes(1);
  });

  it("lets the browser paint before it goes on with what there is to do at once, or with what the drawing says", async () => {
    vi.stubGlobal("requestAnimationFrame", (act: () => void) => setTimeout(act, 16));
    vi.stubGlobal("cancelAnimationFrame", clearTimeout);
    const { session, owner, logic, told } = await started();
    logic.view = { ...EMPTY_VIEW, wake: logic.now };
    const drawn = vi.fn();
    session.subscribe(drawn);
    session.resume(owner);
    expect(drawn).toHaveBeenCalledTimes(1);
    logic.view = EMPTY_VIEW;
    vi.advanceTimersByTime(15);
    expect(drawn).toHaveBeenCalledTimes(1);
    drawn.mockImplementationOnce(() => session.tell({ tell: "selected", span: null }));
    vi.advanceTimersByTime(2);
    expect(told()).toEqual(["open", "selected"]);
    expect(drawn).toHaveBeenCalledTimes(2);
    vi.advanceTimersByTime(20);
    expect(drawn).toHaveBeenCalledTimes(3);
    vi.unstubAllGlobals();
  });

  it("does nothing while it is out of sight, and keeps its place at once", async () => {
    const { session, owner, logic, told } = await started();
    logic.view = { ...EMPTY_VIEW, wake: logic.now + 500 };
    session.resume(owner);
    logic.view = { ...EMPTY_VIEW, byte: 11, wake: logic.now + 500 };
    session.rest();
    expect(told()).toEqual(["open", "left"]);
    expect(owner.onPlace).toHaveBeenCalledWith(11);
    const drawn = vi.fn();
    session.subscribe(drawn);
    vi.advanceTimersByTime(60_000);
    expect(drawn).not.toHaveBeenCalled();
    session.resume(owner);
    expect(drawn).toHaveBeenCalledTimes(1);
  });

  it("says once that the logic failed, and asks it nothing more", async () => {
    const { session, owner, logic, told } = await started();
    session.resume(owner);
    logic.isBroken = true;
    session.tell({ tell: "tool", tool: "find" });
    expect(owner.onBroken).toHaveBeenCalledTimes(1);
    expect(owner.onBroken).toHaveBeenCalledWith(expect.any(WebAssembly.RuntimeError));
    logic.isBroken = false;
    expect(session.key("Ctrl+F", false)).toBe("notMine");
    expect(session.copied()).toBe("");
    session.rest();
    expect(told()).toEqual(["open"]);
    expect(owner.onBroken).toHaveBeenCalledTimes(1);
  });
});
