import { readdirSync, readFileSync } from "node:fs";
import type { ErrorBody, ScreenMessage, ScreenUpdate } from "@fdash-app/contracts";
import { Bench, OK } from "@fdash-app/web-core/testing";
import { describe, expect, test } from "vitest";

/** `fine`, `none` that ever comes, `network`, or the code of a refusal. */
type Answer = string;

/** How every user interface keeps a screen open (docs/architecture/described-screens.md). */
interface Step {
  readonly what: string;
  /** How the core answers from now on; `refuses`: every request with a message of this type. */
  readonly answers?: { readonly open?: Answer; readonly send?: Answer; readonly refuses?: string };
  readonly user?: readonly (
    | { readonly do: "change"; readonly id: string; readonly value: string }
    | { readonly do: "retry" }
    | { readonly do: "close"; readonly isGone?: boolean }
  )[];
  /** The update may be the name of one of the file. */
  readonly core?: {
    readonly session: string;
    readonly update?: string | ScreenUpdate;
    readonly ended?: { readonly error?: ErrorBody };
  };
  readonly resync?: number;
  readonly pass?: number;
  readonly phase?: string;
  readonly error?: object;
  readonly errorNames?: string;
  readonly shows?: Readonly<Record<string, string>>;
  readonly notices?: readonly object[];
  /** What this step alone leads to. */
  readonly opened?: readonly string[];
  readonly closed?: readonly string[];
  readonly sends?: readonly (readonly ScreenMessage[])[];
  readonly told?: readonly object[];
  /** So many files are chosen. */
  readonly calls?: number;
}

interface Cases {
  readonly updates: Readonly<Record<string, ScreenUpdate>>;
  readonly cases: readonly { readonly what: string; readonly steps: readonly Step[] }[];
}

const FOLDER = new URL("../../../packages/contracts/screens/client/", import.meta.url);

const answerOf = (answer: Answer) => {
  if (answer === "fine") return OK;
  if (answer === "none") return new Promise(() => undefined) as never;
  const error = answer === "network" ? { kind: "network" } : { kind: "api", code: answer };
  return { ok: false, error: { ...error, message: "Not now" } } as never;
};

describe.each(readdirSync(FOLDER))("%s", (file) => {
  const { updates, cases } = JSON.parse(readFileSync(new URL(file, FOLDER), "utf8")) as Cases;
  test.each(cases)("$what", async ({ steps }) => {
    let calls = 0;
    const bench = new Bench({
      chooseFiles: async () => {
        calls += 1;
        return [];
      },
    });
    let isStarted = false;
    for (const step of steps) {
      const { opened, closed, sent, told } = bench;
      const before = [opened.length, closed.length, sent.length, told.length, calls] as const;
      if (step.answers?.open !== undefined) bench.onOpen = answerOf(step.answers.open);
      if (step.answers?.send !== undefined) bench.onSend = answerOf(step.answers.send);
      const { refuses } = step.answers ?? {};
      if (refuses !== undefined)
        bench.answers = (messages) =>
          answerOf(messages.some(({ type }) => type === refuses) ? "VALIDATION_ERROR" : "fine");
      if (!isStarted) bench.client.start();
      isStarted = true;
      for (const act of step.user ?? []) {
        if (act.do === "change") bench.client.typing?.change(act.id, act.value);
        else if (act.do === "retry") bench.client.retry(false);
        else bench.client.close(act.isGone);
      }
      if (step.core !== undefined) {
        const { session, update, ...rest } = step.core;
        const drawing = typeof update === "string" ? updates[update] : update;
        bench.tell(session, { ...rest, ...(drawing === undefined ? {} : { update: drawing }) });
      }
      for (let count = 0; count < (step.resync ?? 0); count += 1) bench.resync();
      await (step.pass === undefined ? bench.settle() : bench.pass(step.pass));
      check(step, bench);
      const now = {
        opened: opened.slice(before[0]).map(({ session }) => session),
        closed: closed.slice(before[1]),
        sends: sent.slice(before[2]).map(({ messages }) => messages),
        told: told.slice(before[3]),
        calls: calls - before[4],
      };
      for (const name of ["opened", "closed", "sends", "calls"] as const)
        if (step[name] !== undefined) expect(now[name], `${step.what}: ${name}`).toEqual(step[name]);
      if (step.told !== undefined) expect(now.told, step.what).toMatchObject(step.told);
    }
  });
});

function check(step: Step, { client, phase }: Bench): void {
  const { what } = step;
  if (step.phase !== undefined) expect(phase.kind, what).toBe(step.phase);
  if (step.error !== undefined) expect(phase, what).toMatchObject({ error: step.error });
  if (step.errorNames !== undefined) expect(JSON.stringify(phase), what).toContain(step.errorNames);
  const { view } = client.snapshot();
  for (const [id, value] of Object.entries(step.shows ?? {})) {
    const element = view?.screen.elements.get(id);
    const own = element !== undefined && "value" in element ? element.value : undefined;
    expect(view?.drafts.get(id)?.value ?? own, what).toBe(value);
  }
  if (step.notices !== undefined) expect(view?.notices, what).toMatchObject(step.notices);
}
