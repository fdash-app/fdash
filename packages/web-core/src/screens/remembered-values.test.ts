import { describe, expect, it } from "vitest";
import { Bench, OK, started } from "../testing/screen-bench.ts";

const remember = (id: number, values: Record<string, never> | Record<string, boolean | number>) => ({
  name: "remember" as const,
  id,
  values,
  names: ["wrap", "size"],
});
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

  it("is answered after the page was kept and shown again, so its tab closes at once", async () => {
    const bench = await started();
    bench.draw("s1", [remember(1, { wrap: true })], 2);
    bench.client.sendLast();
    bench.client.comeBack();
    await bench.settle();
    expect(answersIn(bench)).toEqual([[1, undefined]]);
    bench.client.close();
    await bench.settle();
    expect(bench.closed).toEqual(["s1"]);
  });

  it("is sent again when the last request of a page that was kept did not arrive", async () => {
    const bench = await started();
    bench.onRemember = OFFLINE;
    bench.draw("s1", [remember(1, { size: 1 })], 2);
    bench.client.sendLast();
    bench.client.comeBack();
    await bench.settle();
    bench.draw("s1", [remember(2, { size: 2 })], 3);
    bench.onRemember = OK;
    await bench.pass(2_000);
    expect(bench.remembered.at(-1)).toEqual({ size: 2 });
    expect(answersIn(bench)).toEqual([
      [1, undefined],
      [2, undefined],
    ]);
  });

  it("does not wait for more once the tab closes", async () => {
    const bench = await started();
    bench.client.session?.change("0", "Ada");
    bench.client.close();
    await bench.settle();
    expect(bench.closed).toEqual([]);
    const answers = bench.said.length;
    bench.tell("s1", { update: { version: 2, answers, calls: [remember(1, { wrap: true })] } });
    await bench.settle();
    expect(bench.remembered).toEqual([{ wrap: true }]);
    expect(bench.closed).toEqual(["s1"]);
  });

  it("is written when another version of the plugin takes over", async () => {
    const bench = await started();
    bench.draw("s1", [remember(1, { wrap: true })], 2);
    await bench.client.endForNext().stored;
    expect(bench.remembered).toEqual([{ wrap: true }]);
  });

  it("can be what is wrong, so a screen that does not open begins anew without it", async () => {
    const bench = new Bench();
    bench.isRemembering = "phone";
    bench.client.start();
    await bench.settle();
    bench.tell("s1", { ended: { error: { code: "PLUGIN_ERROR", message: "No such list" } } });
    await bench.settle();
    expect(bench.phase).toMatchObject({ kind: "ended", mayBeginAnew: true });
    bench.client.retry(false);
    await bench.settle();
    expect(bench.remembered).toEqual([]);
    bench.tell("s2", { ended: { error: { code: "PLUGIN_ERROR", message: "No such list" } } });
    bench.client.retry(true);
    await bench.settle();
    expect(bench.remembered).toEqual([{}]);
    expect(bench.opened.at(-1)?.session).toBe("s3");
    expect(bench.told).toEqual([]);
  });

  it("is not offered to be forgotten when only another kind of device has some", async () => {
    const bench = new Bench();
    bench.isRemembering = "computer";
    bench.client.start();
    await bench.settle();
    bench.tell("s1", { ended: { error: { code: "PLUGIN_ERROR", message: "No such list" } } });
    await bench.settle();
    expect(bench.phase).toMatchObject({ kind: "ended", mayBeginAnew: false });
  });

  it("is told to be there still when it could not be forgotten", async () => {
    const bench = new Bench();
    bench.isRemembering = "phone";
    bench.client.start();
    await bench.settle();
    bench.tell("s1", { ended: { error: { code: "PLUGIN_ERROR", message: "No such list" } } });
    bench.onRemember = OFFLINE;
    bench.client.retry(true);
    await bench.settle();
    expect(bench.told).toEqual([{ kind: "notForgotten", reason: "offline" }]);
    expect(bench.opened).toHaveLength(2);
  });

  it("is stored before another version of the plugin opens, which waits only so long", async () => {
    let store = (): void => undefined;
    const stored = new Promise<void>((resolve) => {
      store = resolve;
    });
    const next = new Bench();
    next.client.start(undefined, { stored });
    await next.settle();
    expect(next.opened).toEqual([]);
    store();
    await next.settle();
    expect(next.opened).toHaveLength(1);

    const late = new Bench();
    late.client.start(undefined, { stored: new Promise(() => undefined) });
    await late.settle();
    await late.pass(1_999);
    expect(late.opened).toEqual([]);
    await late.pass(1);
    expect(late.opened).toHaveLength(1);
  });
});
