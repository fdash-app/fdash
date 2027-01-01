import { lstat, mkdir, readdir, readFile, readlink, symlink, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { ChangedFileSchema, EntrySchema, encodeQuery, type VfsPathDto } from "@fdash-app/contracts";
import { beforeAll, describe, expect, it } from "vitest";
import { addEditors, firstSteps, saveByJob, step } from "../harness/changed-files.ts";
import { useTestedCore } from "../harness/core.ts";
import { askParts, listingItems, wholeListing } from "../harness/listing-parts.ts";
import { submitOperations } from "../harness/operations.ts";
import { CSRF, change, inMedia, makePlan, stopped, submit, succeeded } from "../harness/requests.ts";
import { undo } from "../harness/undo.ts";

/** What is done every day works in a folder reached through a link, into another root and into none (ADR-0065). */
describe.each([
  { where: "another root", beside: ["other", "target"] },
  { where: "no root", beside: ["beyond"] },
])("a folder reached through a link into $where", { timeout: 60_000 }, ({ beside }) => {
  const core = useTestedCore({
    plugins: true,
    prepare: addEditors,
    roots: [{ id: "media" }, { id: "other" }],
  });
  /** The real folder: beside `media`, in the root `other` or in none. */
  const real = (...names: string[]) => join(core().media, "..", ...beside, ...names);
  const away = (...names: string[]) => inMedia("away", ...names);
  const finish = async (id: string) => succeeded(await stopped(core(), id));
  const planned = async (kind: string, body: unknown) =>
    finish((await submit(core(), (await makePlan(core(), kind, body)).id)).id);
  const moved = async (from: VfsPathDto, to: VfsPathDto) =>
    finish((await submitOperations(core(), [{ type: "move", from, to }])).id);
  const names = async () =>
    wholeListing(await listingItems(await askParts(core(), "/media/away", {}))).entries.map(
      (entry) => entry.displayName,
    );

  beforeAll(async () => {
    await mkdir(real(), { recursive: true });
    await symlink(real(), join(core().media, "away"), "junction");
  });

  it("takes an upload, a new folder, a rename and a delete", async () => {
    const query = encodeQuery({ dir: "/media/away", name: "sent.txt" });
    const headers = { ...CSRF, "content-type": "application/octet-stream" };
    const sent = await core().request(`/fs/upload${query}`, { method: "PUT", headers, body: "sent" });
    expect(EntrySchema.parse(await sent.json()).path).toEqual(away("sent.txt"));
    expect(await readFile(real("sent.txt"), "utf8")).toBe("sent");
    await planned("mkdir", { parent: away(), name: "made" });
    await planned("rename", { path: away("sent.txt"), newName: "renamed.txt" });
    expect((await readdir(real())).sort()).toEqual(["made", "renamed.txt"]);
    await planned("delete", { paths: [away("renamed.txt"), away("made")] });
    expect(await readdir(real())).toEqual([]);
  });

  it("has an item moved out of it and back", async () => {
    await writeFile(real("there.txt"), "there");
    await moved(away("there.txt"), inMedia("there.txt"));
    expect([await readdir(real()), await readFile(join(core().media, "there.txt"), "utf8")]).toEqual([
      [],
      "there",
    ]);
    await moved(inMedia("there.txt"), away("there.txt"));
    expect(await readFile(real("there.txt"), "utf8")).toBe("there");
  });

  it("has a text in it saved by an editor", async () => {
    await writeFile(real("note.txt"), "abc");
    const path = away("note.txt");
    const first = firstSteps("note.txt", "abc", [step(1, 3, 0, "d")], { path });
    const kept = await change(core(), "POST", "/changed-files", first);
    const file = ChangedFileSchema.parse(await kept.json());
    await finish(await saveByJob(core(), file, 1));
    expect(await readFile(real("note.txt"), "utf8")).toBe("abcd");
  });

  // Folders are not watched (OQ-17): a change from outside is there when the folder is read again.
  it("shows what was changed from outside when it is read again", async () => {
    const before = await names();
    await writeFile(real("outside.txt"), "new");
    expect(await names()).toEqual([...before, "outside.txt"].sort());
  });
});

describe("the undo of what was done to a link", { timeout: 60_000 }, () => {
  const core = useTestedCore({ plugins: true });
  const media = (...names: string[]) => join(core().media, ...names);
  const beyond = (...names: string[]) => join(core().media, "..", "beyond", ...names);
  let aimed = "";

  beforeAll(async () => {
    await mkdir(beyond(), { recursive: true });
    await writeFile(beyond("kept.txt"), "kept");
    await mkdir(media("folder"));
    await symlink(beyond(), media("link"), "junction");
    aimed = await readlink(media("link"));
  });

  const isBack = async () => {
    expect((await lstat(media("link"))).isSymbolicLink()).toBe(true);
    expect(await readlink(media("link"))).toBe(aimed);
    expect((await readdir(media())).sort()).toEqual(["folder", "link"]);
    expect(await readdir(media("folder"))).toEqual([]);
    expect(await readFile(beyond("kept.txt"), "utf8")).toBe("kept");
  };

  it("puts a renamed link back and leaves its target", async () => {
    const plan = await makePlan(core(), "rename", { path: inMedia("link"), newName: "other-name" });
    const { id } = await submit(core(), plan.id);
    succeeded(await stopped(core(), id));
    await undo(core(), id);
    await isBack();
  });

  it("puts a moved link back and leaves its target", async () => {
    const [from, to] = [inMedia("link"), inMedia("folder", "link")];
    const { id } = await submitOperations(core(), [{ type: "move", from, to }]);
    succeeded(await stopped(core(), id));
    expect((await lstat(media("folder", "link"))).isSymbolicLink()).toBe(true);
    await undo(core(), id);
    await isBack();
  });
});
