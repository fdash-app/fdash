import type { ScreenElement, ScreenMessage } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { ScreenSession } from "./screen-session.ts";

describe("a border whose place the plugin keeps", () => {
  const opened = () => {
    const said: ScreenMessage[] = [];
    const session = new ScreenSession(
      (message) => said.push({ ...message, n: said.length + 1 }),
      () => undefined,
    );
    const update = (version: number, answers: number, value: number) => {
      const border: ScreenElement = { type: "splitter", id: "border", value };
      const root: ScreenElement = { type: "screen", id: "root", children: ["border"] };
      session.update({
        version,
        answers,
        ...(version === 1 ? { whole: true } : {}),
        elements: [root, border],
      });
    };
    update(1, 0, 50);
    return { session, said, update, place: () => session.view.places.get("border") };
  };

  it("stays where the user put it until the plugin answers that message", () => {
    const { session, update, place } = opened();
    session.act({ type: "change", id: "border", value: 60 });
    session.act({ type: "change", id: "border", value: 70 });
    update(2, 1, 60);
    expect(place()).toBe(70);
    update(3, 2, 70);
    expect(place()).toBeUndefined();
  });

  it("goes back when the plugin does not hear of it, and nothing is told as lost", () => {
    const { session, said, place } = opened();
    session.act({ type: "change", id: "border", value: 60 });
    const [message] = said;
    if (message === undefined) throw new Error("nothing said");
    session.refused(message);
    expect(place()).toBeUndefined();
    expect(session.view.notices).toEqual([]);
  });

  it("moved by keys, is told once with whatever is said next, and stands there meanwhile", () => {
    const { session, said, update, place } = opened();
    session.moveBorder("border", 55);
    session.moveBorder("border", 60);
    // A job goes on, and the plugin draws.
    update(2, 0, 50);
    expect([said, place(), session.isSettled]).toEqual([[], 60, false]);
    session.act({ type: "press", id: "go" });
    expect(said).toMatchObject([
      { type: "change", id: "border", value: 60, seen: 1 },
      { type: "press", id: "go" },
    ]);
    session.bordersStand();
    expect(said).toHaveLength(2);
    update(3, 1, 60);
    expect(place()).toBeUndefined();
  });

  it("moved by keys and then dragged, is told where it was dragged only", () => {
    const { session, said } = opened();
    session.moveBorder("border", 55);
    session.act({ type: "change", id: "border", value: 70 });
    session.bordersStand();
    expect(said).toMatchObject([{ type: "change", id: "border", value: 70 }]);
  });
});
