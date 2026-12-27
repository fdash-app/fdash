import { describe, expect, it } from "vitest";
import { Bench, crash, OK, started } from "../testing/screen-bench.ts";

/** What every user interface does alike stands in `packages/contracts/screens/client`. */
describe("ScreenClient", () => {
  it("sends everything at once when the page goes away, also what is on its way", async () => {
    const bench = await started();
    bench.answers = () => new Promise(() => undefined);
    bench.client.session?.change("0", "A");
    await bench.settle();
    bench.client.session?.change("0", "Ada");
    bench.client.sendLast();
    expect(bench.sent.map(({ messages }) => messages.map(({ n }) => n))).toEqual([[1], [1, 2]]);
    expect(bench.outlived).toBe(1);
  });

  it("asks before the page goes away while what was typed cannot be sent", async () => {
    const bench = await started();
    bench.client.session?.change("0", "Ada");
    await bench.settle();
    expect(bench.client.isAhead).toBe(false);
    bench.onSend = { ok: false, error: { kind: "network", message: "offline" } };
    bench.answer("s1", 2, 1, "Ada");
    bench.client.session?.change("0", "Ada L");
    await bench.settle();
    expect(bench.client.isAhead).toBe(true);
    bench.onSend = OK;
    await bench.pass(2_000);
    expect(bench.client.isAhead).toBe(false);
  });

  it("hands what was typed on to the screen of another version of the plugin", async () => {
    const before = await started();
    before.client.session?.change("0", "Ada");
    const left = before.client.endForNext();
    expect([before.closed, before.told]).toEqual([["s1"], []]);
    const next = new Bench();
    next.client.start(undefined, left);
    await next.settle();
    next.draw("s1");
    await next.settle();
    expect(next.said).toMatchObject([{ type: "change", id: "0", value: "Ada" }]);
  });

  it("tells the plugin that its settings changed, whoever changed them, and not those of another", async () => {
    const bench = await started();
    bench.settingsChanged("other");
    bench.settingsChanged("demo");
    await bench.settle();
    expect(bench.said).toEqual([{ type: "settings", n: 1 }]);
  });

  it("opens again after its plugin crashed, with what it saved, and shows the last drawing until then", async () => {
    const bench = await started();
    bench.state = { step: 2 };
    bench.tell("s1", { ended: { error: crash(4_000) } });
    expect(bench.phase.kind).toBe("opening");
    expect(bench.client.snapshot().view).toBeDefined();
    expect(bench.client.session).toBeUndefined();
    await bench.pass(3_999);
    expect(bench.opened).toHaveLength(1);
    await bench.pass(1);
    expect(bench.opened[1]).toEqual({ session: "s2", state: { step: 2 } });
    bench.draw("s2");
    expect(bench.phase.kind).toBe("open");
  });

  it("stops after four times and offers to begin anew without what it saved", async () => {
    const bench = await started();
    bench.state = { step: 9 };
    for (let attempt = 1; attempt <= 4; attempt += 1) {
      bench.tell(`s${attempt}`, { ended: { error: crash(100) } });
      await bench.pass(5_000);
    }
    bench.tell("s5", { ended: { error: crash(100) } });
    expect(bench.phase).toMatchObject({ kind: "ended", mayBeginAnew: true });
    bench.client.retry(true);
    await bench.settle();
    expect(bench.opened.at(-1)).toEqual({ session: "s6", state: undefined });
  });

  it("answers what the plugin asks, and cancels only tasks of the plugin", async () => {
    const cancelled: string[] = [];
    const job = { taskId: "look", status: "running" } as const;
    const bench = await started({
      findJob: async (jobId) =>
        jobId === "gone" ? "gone" : ({ ...job, jobId, kind: jobId === "plan" ? "plan" : "task" } as never),
      cancelTask: async (jobId) => {
        cancelled.push(jobId);
        return OK;
      },
    });
    const calls = ["task", "plan", "gone"].map((jobId, id) => ({ name: "cancelTask" as const, id, jobId }));
    bench.tell("s1", { update: { version: 2, answers: 0, calls } });
    await bench.settle();
    expect(cancelled).toEqual(["task"]);
    // In whatever order: each answer names its call.
    const answers = bench.said
      .flatMap((message) => (message.type === "answer" ? [[message.call, message.error?.code]] : []))
      .sort();
    expect(answers).toEqual([
      [0, undefined],
      [1, "NOT_FOUND"],
      [2, "NOT_FOUND"],
    ]);
  });

  it("goes on without a message the core does not take, and tells what was typed", async () => {
    const bench = await started();
    const refused = {
      ok: false,
      error: { kind: "api", code: "VALIDATION_ERROR", message: "Too big" },
    } as const;
    bench.onSend = refused;
    bench.client.session?.change("0", "Ada");
    bench.client.localeChanged("cs");
    const { sent } = bench;
    // The core refuses a request for the one message in it that it does not take.
    bench.answers = (messages) => (messages.some(({ type }) => type === "change") ? refused : OK);
    await bench.settle();
    expect(bench.opened).toHaveLength(1);
    expect(bench.phase.kind).toBe("open");
    expect(sent.slice(-2).flatMap(({ messages }) => messages)).toEqual([
      { type: "repeat", n: 1 },
      { type: "locale", locale: "cs", n: 2 },
    ]);
    expect(bench.client.snapshot().view?.notices).toMatchObject([{ label: "Name", text: "Ada" }]);
  });

  it("ends a screen that cannot be drawn, for the plugin's own reasons or while it is drawn", async () => {
    const bench = await started();
    const elements = [{ type: "section", id: "0", title: "One", children: ["0"] }] as never;
    bench.tell("s1", { update: { version: 2, answers: 0, elements } });
    expect(JSON.stringify(bench.phase)).toContain("more than one place");
    expect(bench.closed).toEqual(["s1"]);
    const other = await started();
    other.client.notDrawn("Too much recursion");
    expect(other.phase).toMatchObject({ kind: "ended" });
    expect(JSON.stringify(other.phase)).toContain("Too much recursion");
  });
});
