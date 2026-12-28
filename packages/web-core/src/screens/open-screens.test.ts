import { describe, expect, it } from "vitest";
import type { ScreenOption } from "../plugins/viewers.ts";
import { OpenScreens, type ScreenTab } from "./open-screens.ts";
import type { ScreenClient, ShellNews } from "./screen-client.ts";

const screenOf = (pluginId: string, pluginVersion = "1") =>
  ({ id: `${pluginId}.main`, pluginId, pluginVersion }) as ScreenOption;
const tab = (tabId: string, screen: ScreenOption, isShown = true): ScreenTab => ({ tabId, screen, isShown });

/** What the clients of the tabs were told, in order. */
function opened() {
  const heard: string[] = [];
  /** Tabs whose plugin has answered all that was typed. */
  const settled = new Set<string>();
  const seen = new Map<string, boolean>();
  const open = new OpenScreens(({ tabId }) => {
    const say = (what: string) => void heard.push(`${tabId} ${what}`);
    return {
      get isFinished() {
        return settled.has(tabId);
      },
      isAhead: tabId === "slow",
      sendLast: () => say("last"),
      comeBack: () => say("back"),
      seenChanged: (isSeen: boolean) => void seen.set(tabId, isSeen),
      start: (_carried: unknown, before: { left?: unknown }) =>
        say(before.left === undefined ? "start" : "go on"),
      close: (isGone: boolean) => say(isGone ? "gone" : "close"),
      endForNext: () => {
        say("end");
        return { left: tabId === "typed" ? {} : undefined, stored: Promise.resolve() };
      },
      jobsChanged: () => undefined,
      tell: (news: ShellNews) => say(news.type === "plan" ? `${news.planId} ${news.state}` : news.type),
    } as unknown as ScreenClient;
  });
  return { open, heard, settled, seen, take: () => heard.splice(0) };
}

describe("the open screens", () => {
  it("start when their tab is seen, go on behind another one and end with it", () => {
    const { open, take } = opened();
    open.keep([tab("a", screenOf("x")), tab("b", screenOf("y"), false)]);
    expect(take()).toEqual(["a start"]);
    open.keep([tab("a", screenOf("x"), false), tab("b", screenOf("y"))]);
    expect(take()).toEqual(["b start"]);
    open.keep([tab("b", screenOf("y"))]);
    expect(take()).toEqual(["a close"]);
    expect(open.clientOf("a")).toBeUndefined();
  });

  it("are seen when their tab is on screen and the window is", () => {
    const { open, seen } = opened();
    open.keep([tab("a", screenOf("x")), tab("b", screenOf("y"))]);
    expect([...seen]).toEqual([
      ["a", true],
      ["b", true],
    ]);
    open.keep([tab("a", screenOf("x")), tab("b", screenOf("y"), false)]);
    expect(seen.get("b")).toBe(false);
    open.windowSeen(false);
    expect(seen.get("a")).toBe(false);
    open.windowSeen(true);
    expect([seen.get("a"), seen.get("b")]).toEqual([true, false]);
  });

  it("send what was typed in a closed tab when the page goes away, until it is answered", () => {
    const { open, settled, take } = opened();
    open.keep([tab("a", screenOf("x")), tab("slow", screenOf("y"))]);
    open.keep([tab("a", screenOf("x"))]);
    take();
    expect(open.isAhead).toBe(true);
    open.sendLast();
    expect(take()).toEqual(["a last", "slow last"]);
    settled.add("slow");
    expect(open.isAhead).toBe(false);
    open.sendLast();
    expect(take()).toEqual(["a last"]);
    open.comeBack();
    expect(take()).toEqual(["a back"]);
  });

  it("keep where borders were put until the tab closes, also with another version of the plugin", () => {
    const { open } = opened();
    open.keep([tab("a", screenOf("x"))]);
    open.moveBorders("a", { list: 40, text: 60 });
    open.moveBorders("a", { list: undefined });
    open.keep([tab("a", screenOf("x", "2"), false)]);
    expect(open.bordersOf("a")).toEqual({ text: 60 });
    open.keep([]);
    expect(open.bordersOf("a")).toEqual({});
  });

  it("take them along to another window", async () => {
    const [{ open }, other] = [opened(), opened()];
    open.moveBorders("a", { list: 40 });
    const dialogs = { isNone: true, subscribe: () => () => undefined, whenNone: async () => true };
    const left = await open.handOver("a", { leaveFields: () => undefined, dialogs });
    expect(left).toEqual({ borders: { list: 40 } });
    open.release("a");
    expect(open.bordersOf("a")).toEqual({});
    other.open.receive("a", left ?? {});
    other.open.keep([tab("a", screenOf("x"))]);
    expect(other.open.bordersOf("a")).toEqual({ list: 40 });
  });

  it("begin anew with another version of their plugin", () => {
    const { open, take } = opened();
    open.keep([tab("a", screenOf("x"))]);
    take();
    open.keep([tab("a", screenOf("x", "2"))]);
    expect(take()).toEqual(["a end", "a start"]);
  });

  it("go on with what was typed in the version before, also behind another tab", () => {
    const { open, take } = opened();
    open.keep([tab("typed", screenOf("x")), tab("a", screenOf("x"))]);
    take();
    open.keep([tab("typed", screenOf("x", "2"), false), tab("a", screenOf("x", "2"), false)]);
    expect(take()).toEqual(["typed end", "a end", "typed go on"]);
  });

  it("are gone when their tab stays without them, as when the plugin was switched off", () => {
    const { open, take } = opened();
    open.keep([tab("a", screenOf("x")), tab("b", screenOf("x"))], ["a", "b"]);
    take();
    open.keep([], ["a"]);
    expect(take()).toEqual(["a gone", "b close"]);
  });

  it("tell who listens only when a screen came or went", () => {
    const { open } = opened();
    let told = 0;
    const stop = open.subscribe(() => told++);
    open.keep([tab("a", screenOf("x"))]);
    open.keep([tab("a", screenOf("x"))]);
    expect(told).toBe(1);
    stop();
    open.closeAll();
    expect(told).toBe(1);
  });

  it("hear whether the preview of a plan became a job", () => {
    const { open, take } = opened();
    open.keep([tab("a", screenOf("x"))]);
    take();
    open.previewChanged({ planId: "one", isAgreed: false });
    open.previewChanged({ planId: "one", isAgreed: true });
    open.previewChanged(null);
    open.previewChanged({ planId: "two", isAgreed: false });
    open.previewChanged(null);
    expect(take()).toEqual(["a one shown", "a one started", "a two shown", "a two closed"]);
  });
});
