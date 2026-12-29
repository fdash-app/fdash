import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join, resolve } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { appIdentity } from "./app-identity.ts";

const REPO = resolve(import.meta.dirname, "../../..");
const CONFIG = "apps/desktop/electron-builder.config.cjs";
let checkout: string;

/** A checkout in which nothing was staged, whatever this one holds. */
beforeEach(() => {
  mkdirSync(join(REPO, ".test-tmp"), { recursive: true });
  checkout = mkdtempSync(join(REPO, ".test-tmp/desktop-package-"));
  mkdirSync(join(checkout, "apps/desktop"), { recursive: true });
  for (const file of ["apps/desktop/package.json", CONFIG]) {
    copyFileSync(join(REPO, file), join(checkout, file));
  }
});

afterEach(() => {
  rmSync(checkout, { recursive: true, force: true });
});

const load = () =>
  createRequire(import.meta.url)(join(checkout, CONFIG)) as {
    readonly appId: string;
    readonly productName: string;
    readonly icon: string;
    readonly artifactName: string;
    readonly deb: { readonly packageName: string };
    readonly win: { readonly executableName: string };
    readonly beforePack: () => void;
    readonly electronFuses: object;
  };

it("names the data folder in the package, for the app to read", () => {
  const read = (file: string) => readFileSync(join(REPO, file), "utf8");
  expect(read("tooling/desktop/stage-desktop.mjs")).toContain("dataFolder: identity.dataFolder,");
  const main = read("apps/desktop/src/main/main.ts");
  expect(main).toContain(
    'dataFolderOf(createRequire(import.meta.url)(join(app.getAppPath(), "package.json")))',
  );
  // Before it an await would let `ready` come first, and Chromium make a folder beside the one that was asked for.
  const before = main.slice(0, main.indexOf('"userData",')).replace(/^\s*\/\/.*$/gm, "");
  expect(before).not.toContain("await ");
});

describe("the packaging of the desktop app", () => {
  it("can be loaded without a staged tree, and then packages nothing", () => {
    expect(load().beforePack).toThrow("run tooling/desktop/stage-desktop.mjs first");
  });

  it.each(["stable", "beta"] as const)("packages a staged tree as the %s app that it is", (channel) => {
    mkdirSync(join(checkout, "apps/desktop/stage/app"), { recursive: true });
    const identity = appIdentity(channel);
    const { packageName, ...rest } = identity;
    const manifest = { name: packageName, ...rest, coreVersion: "1.2.3" };
    writeFileSync(join(checkout, "apps/desktop/stage/app/package.json"), JSON.stringify(manifest));
    const config = load();
    expect(config.beforePack).not.toThrow();
    expect(config).toMatchObject({ appId: identity.appId, productName: identity.productName });
    expect(config.artifactName).toMatch(new RegExp(`^${packageName}-\\$\\{version\\}-core-1\\.2\\.3-\\$`));
    expect(config.deb.packageName).toBe(packageName);
    expect(config.win.executableName).toBe(identity.windowsExecutable);
  });

  it("has the icon of fdash, a PNG large enough for every system", () => {
    const png = readFileSync(join(REPO, "apps/desktop", load().icon));
    expect(png.subarray(0, 8).toString("hex")).toBe("89504e470d0a1a0a");
    // Width and height stand first in the header of a PNG.
    expect(Math.min(png.readUInt32BE(16), png.readUInt32BE(20))).toBeGreaterThanOrEqual(512);
  });

  it("makes an app whose executable is no Node, for it brings one of its own", () => {
    expect(load().electronFuses).toEqual({ runAsNode: false, enableNodeOptionsEnvironmentVariable: false });
  });

  it("pins the Node of .node-version for each system", () => {
    const version = readFileSync(join(REPO, ".node-version"), "utf8").trim();
    const pins = readFileSync(join(REPO, "tooling/desktop/node-files.sha256"), "utf8").trim();
    const names = pins.split("\n").map((line) => /^[0-9a-f]{64} {2}(\S+)$/.exec(line)?.[1]);
    expect(names).toEqual([`node-v${version}-linux-x64.tar.gz`, `node-v${version}-win-x64.zip`]);
  });
});
