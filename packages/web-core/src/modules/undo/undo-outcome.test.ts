import type { JobDto, PlanDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { undoOutcome } from "./undo-outcome.ts";

const at = (...segments: string[]) => ({ rootId: "work", segments });
type Operations = PlanDto["operations"];
const move = (from: string, to: string, name = "x") =>
  ({ type: "move", from: at(from, name), to: at(to, name) }) as const;

function job(id: string, operations: Operations, extra: Partial<JobDto> = {}): JobDto {
  return {
    id,
    kind: "plan",
    status: "succeeded",
    label: { kind: "text", text: id },
    plan: {
      id: `plan-${id}`,
      title: "",
      origin: { kind: "core" },
      operations,
      conflictPolicy: "skip",
      requiresConfirmation: false,
    },
    progress: { phase: "working", bytesDone: 0, itemsDone: 0 },
    createdAt: 1,
    attempt: 1,
    ...extra,
  };
}

const outcome = (of: Operations, undo: Operations, extra: Partial<JobDto> = {}) => {
  const back = job("u", undo, { undoes: "a", ...extra });
  return undoOutcome(back, [job("a", of), back]);
};

describe("what an undo did", () => {
  const three = [move("in", "out", "a"), move("in", "out", "b"), move("in", "out", "c")];

  it("is so many of the items of its job", () => {
    const undo = [move("out", "in", "b"), move("out", "in", "a")];
    expect(outcome(three, undo)).toEqual({ done: 2, total: 3 });
    expect(outcome(three, undo, { result: { itemsSkipped: 1 } })).toEqual({ done: 1, total: 3 });
  });

  it("needs no total when everything went back", () => {
    const made: Operations = [
      { type: "mkdir", path: at("new") },
      { type: "rename", path: at("new", "a"), newName: "b" },
    ];
    const undo: Operations = [
      { type: "rename", path: at("new", "b"), newName: "a" },
      { type: "delete", path: at("new") },
    ];
    expect(outcome(made, undo)).toEqual({ done: 2 });
    expect(outcome(made, undo.slice(0, 1))).toEqual({ done: 1, total: 2 });
  });

  it("claims no total when the two count different things, as a folder that goes back file by file", () => {
    const folder = [move("in", "out", "Docs"), move("in", "out", "b"), move("in", "out", "c")];
    const file = { type: "move", from: at("out", "Docs", "1"), to: at("in", "Docs", "1") } as const;
    expect(outcome(folder, [file])).toEqual({ done: 1 });
    const alone = job("u", [file], { undoes: "gone" });
    expect(undoOutcome(alone, [alone])).toEqual({ done: 1 });
  });

  it("is told only of an undo that ended well", () => {
    expect(outcome(three, three, { status: "running" })).toBeUndefined();
    expect(outcome(three, three, { status: "cancelled" })).toBeUndefined();
    const plain = job("a", three);
    expect(undoOutcome(plain, [plain])).toBeUndefined();
  });
});
