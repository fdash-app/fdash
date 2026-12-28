import { describe, expect, it } from "vitest";
import { errorReason, errorValues } from "./error-reason.ts";

describe("errorReason", () => {
  it("takes the code of an api error", () => {
    expect(errorReason({ kind: "api", code: "ROOT_READ_ONLY", message: "x" })).toBe("ROOT_READ_ONLY");
  });

  it("takes the first known issue code of an invalid plan", () => {
    const details = {
      issues: [
        { operationIndex: 0, code: "VALIDATION_ERROR", message: "a" },
        "junk",
        { operationIndex: 0, code: "TEAPOT", message: "b" },
        { operationIndex: 1, code: "CYCLE", message: "c" },
        { operationIndex: 2, code: "ALREADY_EXISTS", message: "d" },
      ],
    };
    expect(
      errorReason({ kind: "api", code: "VALIDATION_ERROR", message: "The plan is not valid", details }),
    ).toBe("CYCLE");
  });

  it("keeps VALIDATION_ERROR when the issues say nothing more", () => {
    expect(errorReason({ kind: "api", code: "VALIDATION_ERROR", message: "x" })).toBe("VALIDATION_ERROR");
    expect(
      errorReason({ kind: "api", code: "VALIDATION_ERROR", message: "x", details: { issues: "no" } }),
    ).toBe("VALIDATION_ERROR");
  });

  it("tells a root that is not there from other failures of a disk", () => {
    const failed = (reason: string) =>
      errorReason({ kind: "api", code: "IO_ERROR", message: "x", details: { path: "/e", reason } });
    expect(failed("rootMissing")).toBe("rootMissing");
    expect(failed("EIO")).toBe("IO_ERROR");
  });

  it("tells another disk in a drive from other failures of a disk", () => {
    const details = { path: "/e", reason: "otherDisk" };
    expect(errorReason({ kind: "api", code: "IO_ERROR", message: "x", details })).toBe("otherDisk");
    expect(errorReason({ kind: "api", code: "CONFLICT", message: "x", details })).toBe("CONFLICT");
  });

  it("tells a plugin that needs a restart first from a change elsewhere", () => {
    const details = { pluginId: "movies", reason: "restartFirst" };
    expect(errorReason({ kind: "api", code: "CONFLICT", message: "x", details })).toBe("restartFirst");
    const other = { reason: "startedOtherwise" };
    expect(errorReason({ kind: "api", code: "CONFLICT", message: "x", details: other })).toBe(
      "startedOtherwise",
    );
  });

  it("tells a plugin that does not run from one that failed, and says which and why", () => {
    const why = "requires plugin API ^0.6.2; this fdash implements 0.7.0";
    const details = { pluginId: "keeper", reason: "notRunning", status: "failed", why };
    const refused = { kind: "api", code: "PLUGIN_ERROR", message: "x", details } as const;
    expect(errorReason(refused)).toBe("pluginRefused");
    const disabled = { ...refused, details: { ...details, status: "disabled" } };
    expect(errorReason(disabled)).toBe("pluginNotRunning");
    expect(errorValues(refused)).toEqual({ plugin: "keeper", why });
    const crashed = { kind: "api", code: "PLUGIN_ERROR", message: "x" } as const;
    expect(errorReason(crashed)).toBe("PLUGIN_ERROR");
    expect(errorValues(crashed)).toEqual({});
  });

  it("names failures without an answer", () => {
    expect(errorReason({ kind: "network", message: "offline" })).toBe("network");
    expect(errorReason({ kind: "protocol", message: "bad body" })).toBe("protocol");
  });
});
