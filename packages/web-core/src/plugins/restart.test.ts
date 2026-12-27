import type { RestartStateDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { type KnownRestart, restartAttention, restartPhase, withRestart } from "./restart.ts";

const idle: RestartStateDto = { status: "idle", pendingChanges: false, runningJobs: 0, startId: "a" };
const pending: RestartStateDto = { ...idle, pendingChanges: true };
const scheduled: RestartStateDto = { ...idle, status: "scheduled", mode: "afterJobs", requestedAt: 1 };
const restarting: RestartStateDto = { ...idle, status: "restarting", mode: "now", requestedAt: 1 };
const next: RestartStateDto = { ...idle, startId: "b" };

const after = (...heard: readonly RestartStateDto[]) =>
  heard.reduce<KnownRestart | undefined>(withRestart, undefined);
const phaseAfter = (...heard: readonly RestartStateDto[]) => restartPhase(after(...heard));

describe("a restart as the page knows it (brief 11.11)", () => {
  it("asks for attention while changes wait or a restart is scheduled", () => {
    expect([undefined, idle, pending, scheduled].map(restartAttention)).toEqual([false, false, true, true]);
  });

  it("is restarting until another start answers, and over from then on", () => {
    expect(phaseAfter()).toBe("none");
    expect(phaseAfter(idle)).toBe("none");
    expect(phaseAfter(idle, restarting)).toBe("restarting");
    expect(phaseAfter(restarting, next)).toBe("restarted");
    expect(phaseAfter(restarting, next, next)).toBe("restarted");
  });

  it("does not go back for an older answer of the core that restarts", () => {
    expect(after(idle, restarting, pending)).toEqual({ state: restarting, isOver: false });
    expect(phaseAfter(idle, restarting, pending, next)).toBe("restarted");
  });

  it("is over also when nobody heard it begin, if the user was told of it", () => {
    expect(phaseAfter(pending, next)).toBe("restarted");
    expect(phaseAfter(scheduled, next)).toBe("restarted");
  });

  it("goes on after a restart that nobody was told of, or that was cancelled", () => {
    expect(phaseAfter(idle, next)).toBe("none");
    expect(after(scheduled, idle)).toEqual({ state: idle, isOver: false });
    expect(phaseAfter(scheduled, idle, next)).toBe("none");
    expect(phaseAfter(pending, idle, next)).toBe("none");
  });

  it("ignores an answer of the core before the restart that comes after one of the new core", () => {
    expect(after(idle, next, pending)).toEqual(after(idle, next));
    expect(phaseAfter(idle, next, pending, next)).toBe("none");
  });

  it("starts from what the page hears first, so a page that was loaded again is not loaded once more", () => {
    expect(phaseAfter(next)).toBe("none");
    expect(phaseAfter({ ...next, pendingChanges: true })).toBe("none");
  });
});
