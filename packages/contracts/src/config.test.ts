import { describe, expect, it } from "vitest";
import { FdashConfigSchema, MAX_WRITE_FILE_KILOBYTES } from "./config.ts";

describe("FdashConfigSchema", () => {
  it("fills every default from the brief when nothing is given", () => {
    const config = FdashConfigSchema.parse({ version: 1 });
    expect(config).toEqual({
      version: 1,
      server: { host: "127.0.0.1", port: 8080, publicUrl: null, logLevel: "info" },
      jobs: {
        maxConcurrent: 4,
        maxConcurrentPerRoot: 2,
        fastLaneSlots: 2,
        retentionDays: 30,
        draftExpiryHours: 24,
        cancelGraceSeconds: 5,
        heartbeatTimeoutSeconds: 15,
        verifyCrossDeviceMoveWithChecksum: false,
        synchronousFileCalls: true,
      },
      plans: { ttlMinutes: 30, maxPerUser: 50, maxTotalMegabytes: 50, maxWriteFileKilobytes: 1024 },
      changes: { keepDays: 30 },
      uploads: { maxFileMegabytes: 4096 },
      plugins: {
        idleShutdownMinutes: 5,
        callTimeoutSeconds: 5,
        maxHeapMegabytes: 256,
        maxWasmMegabytes: 512,
        recycleAboveMegabytes: 600,
      },
      renditions: { cacheMegabytes: 1024, renderTimeoutSeconds: 15 },
    });
  });

  it("rejects unknown keys at every level (typos must stop startup)", () => {
    expect(FdashConfigSchema.safeParse({ version: 1, srever: {} }).success).toBe(false);
    expect(FdashConfigSchema.safeParse({ version: 1, server: { prot: 1 } }).success).toBe(false);
  });

  it("knows no setting of what fdash works with", () => {
    expect(FdashConfigSchema.safeParse({ version: 1, roots: [{ id: "m", path: "/m" }] }).success).toBe(false);
    expect(FdashConfigSchema.safeParse({ version: 1, desktop: { drives: false } }).success).toBe(false);
  });

  it("caps writeFile content at about 1 MiB, the most a JSON message may carry (P-13)", () => {
    const withLimit = (maxWriteFileKilobytes: number) =>
      FdashConfigSchema.safeParse({ version: 1, plans: { maxWriteFileKilobytes } }).success;
    expect(MAX_WRITE_FILE_KILOBYTES).toBe(1024);
    expect(withLimit(1)).toBe(true);
    expect(withLimit(MAX_WRITE_FILE_KILOBYTES)).toBe(true);
    expect(withLimit(MAX_WRITE_FILE_KILOBYTES + 1)).toBe(false);
    expect(withLimit(0)).toBe(false);
  });

  it("validates ranges and the public URL", () => {
    expect(FdashConfigSchema.safeParse({ version: 1, server: { port: 70000 } }).success).toBe(false);
    expect(FdashConfigSchema.safeParse({ version: 1, server: { publicUrl: "not a url" } }).success).toBe(
      false,
    );
    expect(FdashConfigSchema.safeParse({ version: 1, jobs: { maxConcurrent: 0 } }).success).toBe(false);
    expect(
      FdashConfigSchema.parse({ version: 1, server: { publicUrl: "https://files.example.org" } }).server
        .publicUrl,
    ).toBe("https://files.example.org");
  });
});
