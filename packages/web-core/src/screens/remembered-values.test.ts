import { describe, expect, it } from "vitest";
import { type Bench, OK, started } from "../testing/screen-bench.ts";

const remember = (id: number, values: Record<string, never> | Record<string, boolean | number>) =>
  ({ name: "remember", id, values }) as const;
const answersIn = (bench: Bench) =>
  bench.said.flatMap((said) => (said.type === "answer" ? [[said.call, said.error?.code]] : []));
const OFFLINE = { ok: false, error: { kind: "network", message: "offline" } } as const;

describe("what a screen remembers", () => {
  it("is written a moment after the last change, together, and answered then", async () => {
    const bench = await started();
    bench.draw("s1", [remember(1, { wrap: true, size: 14 })], 2);
    bench.draw("s1", [remember(2, { size: 16 })], 3);
    await bench.settle();
    expect(bench.remembered).toEqual([]);
    expect(answersIn(bench)).toEqual([]);
    await bench.pass(500);
    expect(bench.remembered).toEqual([{ wrap: true, size: 16 }]);
    expect(answersIn(bench)).toEqual([
      [1, undefined],
      [2, undefined],
    ]);
  });

  it("is written when its tab closes, before the session ends", async () => {
    const bench = await started();
    bench.draw("s1", [remember(1, { wrap: true })], 2);
    bench.client.close();
    await bench.settle();
    expect(bench.remembered).toEqual([{ wrap: true }]);
    expect(bench.closed).toEqual(["s1"]);
  });

  it("goes with the page, also what is on its way", async () => {
    const bench = await started();
    bench.draw("s1", [remember(1, { wrap: true })], 2);
    await bench.pass(500);
    bench.draw("s1", [remember(2, { size: 1 })], 3);
    bench.client.sendLast();
    expect(bench.remembered.at(-1)).toEqual({ size: 1 });
  });

  it("is tried again when the core was not reached, with what changed since", async () => {
    const bench = await started();
    bench.onRemember = OFFLINE;
    bench.draw("s1", [remember(1, { wrap: true, size: 1 })], 2);
    await bench.pass(500);
    expect(answersIn(bench)).toEqual([]);
    bench.draw("s1", [remember(2, { size: 2 })], 3);
    bench.onRemember = OK;
    await bench.pass(2_000);
    expect(bench.remembered.at(-1)).toEqual({ wrap: true, size: 2 });
    expect(answersIn(bench)).toEqual([
      [1, undefined],
      [2, undefined],
    ]);
  });

  it("tells the plugin why the core does not take it", async () => {
    const bench = await started();
    bench.onRemember = { ok: false, error: { kind: "api", code: "VALIDATION_ERROR", message: "Too large" } };
    bench.draw("s1", [remember(1, { wrap: true })], 2);
    await bench.pass(500);
    expect(answersIn(bench)).toEqual([[1, "VALIDATION_ERROR"]]);
  });

  it("is forgotten with what waits, and the screen opens anew with what was typed", async () => {
    const bench = await started();
    bench.state = { step: "two" };
    bench.client.session?.change("0", "Ada");
    bench.draw("s1", [remember(1, { wrap: true })], 2);
    expect(await bench.client.resetRemembered()).toBeNull();
    await bench.settle();
    expect(bench.remembered).toEqual([{}]);
    expect(bench.closed).toEqual(["s1"]);
    expect(bench.opened.at(-1)).toEqual({ session: "s2", state: { step: "two" } });
    bench.draw("s2");
    expect(bench.phase.kind).toBe("open");
  });

  it("stays when the core was not reached, and the screen goes on", async () => {
    const bench = await started();
    bench.onRemember = OFFLINE;
    expect(await bench.client.resetRemembered()).toMatchObject({ message: "offline" });
    await bench.settle();
    expect(bench.opened).toHaveLength(2);
  });
});
