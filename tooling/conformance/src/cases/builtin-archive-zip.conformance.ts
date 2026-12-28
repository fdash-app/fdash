import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { writeZip } from "@fdash-app/bench/zip-fixture";
import {
  DirectoryListingSchema,
  formatPathText,
  PluginCommandResultSchema,
  RootSchema,
  type VfsPathDto,
} from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { addBuiltinPlugin } from "../harness/builtin-plugin.ts";
import { useTestedCore } from "../harness/core.ts";
import { carryOut, copyInto, runCommand } from "../harness/plugins.ts";
import { change, inMedia, stopped, submit } from "../harness/requests.ts";

/** Larger than one piece of a stream (1 MiB) and than what waits on the link, and no two pieces are the same. */
const LARGE = Buffer.from(
  Array.from({ length: 6 << 20 }, (_, index) => (index ^ (index >> 11) ^ (index >> 19)) & 0xff),
);

/** The archive with another CRC-32 for its last file. */
function withWrongCrc(zip: Buffer): Buffer {
  const record = zip.lastIndexOf(Buffer.from("PK\x01\x02"));
  zip.writeUInt32LE(zip.readUInt32LE(record + 16) ^ 1, record + 16);
  return zip;
}

const entry = (name: string, content: Buffer) => ({ name, read: () => Promise.resolve(content) });

/** An archive with nothing in it: only the record of its end. */
const EMPTY_ZIP = Buffer.concat([Buffer.from("PK\x05\x06"), Buffer.alloc(18)]);

describe("the zip plugin of fdash", { timeout: 60_000 }, () => {
  const core = useTestedCore({
    plugins: true,
    shipped: true,
    async prepare({ plugins, media }) {
      await addBuiltinPlugin(plugins, "archive-zip");
      await writeZip(join(media, "inner.zip"), [entry("deep/large.bin", LARGE)]);
      await writeZip(join(media, "small.zip"), [entry("a/small.txt", Buffer.from("small"))]);
      const inner = await readFile(join(media, "inner.zip"));
      await writeZip(join(media, "outer.zip"), [
        entry("readme.txt", Buffer.from("R")),
        entry("sub/inner.zip", inner),
      ]);
      const base64 = (bytes: Buffer) => ({ base64: bytes.toString("base64") });
      const unsized = {
        "unsized-inner.zip": base64(await readFile(join(media, "small.zip"))),
        "unsized-empty.zip": base64(EMPTY_ZIP),
        "unsized-no.zip": "no archive",
        "unsized-notes.txt": "note ".repeat(1000),
        "unsized-nothing.txt": "",
      };
      await writeFile(join(media, "unsized.arc"), JSON.stringify(unsized));
      const damaged = join(media, "damaged.zip");
      await writeZip(damaged, [entry("sound.txt", Buffer.from("S")), entry("wrong.bin", LARGE)]);
      await writeFile(damaged, withWrongCrc(await readFile(damaged)));
    },
  });

  async function open(source: VfsPathDto): Promise<VfsPathDto> {
    const response = await change(core(), "POST", "/mounts", { source });
    const text = await response.text();
    expect(response.status, text).toBe(200);
    return RootSchema.parse((JSON.parse(text) as { root: unknown }).root).path;
  }

  const ask = (route: string, path: VfsPathDto, headers = {}) =>
    core().request(`${route}?path=${encodeURIComponent(formatPathText(path))}`, { headers });

  async function namesIn(path: VfsPathDto): Promise<string[]> {
    const response = await ask("/fs/list", path);
    expect(response.status).toBe(200);
    return DirectoryListingSchema.parse(await response.json()).entries.map((item) => item.displayName);
  }

  it("opens an archive inside an archive and reads a file of it, whole and in part", async () => {
    const outer = await open(inMedia("outer.zip"));
    expect((await namesIn(outer)).sort()).toEqual(["readme.txt", "sub"]);
    const inner = await open({ ...outer, segments: ["sub", "inner.zip"] });
    expect(await namesIn({ ...inner, segments: ["deep"] })).toEqual(["large.bin"]);
    const large = { ...inner, segments: ["deep", "large.bin"] };
    const whole = await ask("/fs/content", large);
    expect(whole.status).toBe(200);
    expect(Buffer.from(await whole.arrayBuffer()).equals(LARGE)).toBe(true);
    const from = 5 << 20;
    const part = await ask("/fs/content", large, { range: `bytes=${from}-${from + 99}` });
    expect(part.status).toBe(206);
    expect(Buffer.from(await part.arrayBuffer()).equals(LARGE.subarray(from, from + 100))).toBe(true);
  });

  it("copies out of an archive inside an archive in a job", async () => {
    const outer = await open(inMedia("outer.zip"));
    const inner = await open({ ...outer, segments: ["sub", "inner.zip"] });
    await mkdir(join(core().media, "copied"));
    await copyInto(core(), { ...inner, segments: ["deep"] }, "copied");
    expect((await readFile(join(core().media, "copied/deep/large.bin"))).equals(LARGE)).toBe(true);
  });

  it("unpacks in a job", async () => {
    const command = "archive-zip.unpack-to-folder";
    const { plan } = await runCommand(core(), "plan", command, [inMedia("inner.zip")], inMedia());
    await carryOut(core(), plan.id);
    expect((await readFile(join(core().media, "inner/deep/large.bin"))).equals(LARGE)).toBe(true);
  });

  it("unpacks an archive of which the archive around it tells no size", async () => {
    const around = await open(inMedia("unsized.arc"));
    const unpack = (name: string) => {
      const archive = { ...around, segments: [name] };
      return runCommand(core(), "plan", "archive-zip.unpack-to-folder", [archive], inMedia());
    };
    await carryOut(core(), (await unpack("unsized-inner.zip")).plan.id);
    expect(await readFile(join(core().media, "unsized-inner/a/small.txt"), "utf8")).toBe("small");
    await carryOut(core(), (await unpack("unsized-empty.zip")).plan.id);
    expect(await readdir(join(core().media, "unsized-empty"))).toEqual([]);
    const job = await stopped(core(), (await submit(core(), (await unpack("unsized-no.zip")).plan.id)).id);
    expect(JSON.stringify(job)).toContain("Not a zip archive");
  });

  it("packs files of which their archive tells no size, compressed and ready for more than 4 GiB", async () => {
    const around = await open(inMedia("unsized.arc"));
    const names = ["unsized-notes.txt", "unsized-nothing.txt"];
    const selection = names.map((name) => ({ ...around, segments: [name] }));
    const { form } = await runCommand(core(), "form", "archive-zip.pack", selection, inMedia());
    const answer = await change(core(), "POST", `/plugins/archive-zip/forms/${form.id}`, {
      values: { name: "packed.zip" },
    });
    const { plan } = PluginCommandResultSchema.parse(await answer.json()) as { plan: { id: string } };
    await carryOut(core(), plan.id);
    const packed = await readFile(join(core().media, "packed.zip"));
    // The version that a reader needs for ZIP64, and the method "deflated", in the first header.
    expect([packed.readUInt16LE(4), packed.readUInt16LE(8)]).toEqual([45, 8]);
    expect(packed.length).toBeLessThan(1000);
    const inside = await open(inMedia("packed.zip"));
    expect((await namesIn(inside)).sort()).toEqual(names);
    const notes = await ask("/fs/content", { ...inside, segments: ["unsized-notes.txt"] });
    expect(await notes.text()).toBe("note ".repeat(1000));
  });

  it("leaves nothing of a file whose bytes are not those that were packed", async () => {
    const command = "archive-zip.unpack-to-folder";
    const { plan } = await runCommand(core(), "plan", command, [inMedia("damaged.zip")], inMedia());
    const job = await stopped(core(), (await submit(core(), plan.id)).id);
    expect(job).toMatchObject({ status: "failed" });
    expect(JSON.stringify(job)).toContain("CRC mismatch");
    expect(await readdir(join(core().media, "damaged"))).toEqual(["sound.txt"]);
  });
});
