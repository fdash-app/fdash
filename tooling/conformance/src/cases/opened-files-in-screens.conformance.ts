import { randomUUID } from "node:crypto";
import { appendFile, mkdir, rename, rm, stat, utimes, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { setTimeout } from "node:timers/promises";
import { ScreenUpdateSchema } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { useTestedCore } from "../harness/core.ts";
import { EventClient } from "../harness/events.ts";
import { addPlugin } from "../harness/plugins.ts";
import { change } from "../harness/requests.ts";

/** The plugin `screens` of the suite and its counterpart in Rust, each once more without the permission to read. */
const READERS = [
  ["JavaScript", "js", "js-reader"],
  ["WebAssembly", "wasm", "wasm-reader"],
] as const;

describe.each(READERS)(
  "the files an open screen in %s has",
  { timeout: 60_000 },
  (_language, runtime, id) => {
    const core = useTestedCore({
      plugins: true,
      async prepare({ plugins, media }) {
        for (const fs of ["read", "none"] as const)
          await addPlugin(plugins, fs === "read" ? id : `${id}-blind`, runtime, {
            ...{ commands: [], uses: ["screens"], screens: ["echo"], fs },
            ...(runtime === "js" ? { code: "tooling/conformance/plugins/screens/server.js" } : {}),
          });
        await writeFile(join(media, "log.txt"), "one");
      },
    });
    const file = (name: string) => join(core().media, name);

    /** An open screen; `ask` answers what the plugin shows of a message, once it does. */
    const opened = async (plugin: string = id) => {
      const events = await EventClient.welcomed(core());
      const screen = `/plugins/${plugin}/screens/${plugin}.echo`;
      const session = randomUUID();
      const send = async (body: object) => {
        const sent = await change(core(), "POST", `${screen}/messages`, { session, messages: [], ...body });
        expect(sent.status).toBe(204);
      };
      const open = await change(core(), "POST", screen, { session, opening: { locale: "en" } });
      expect(open.status).toBe(204);
      // It takes what it is told only once it shows something.
      await events.next("screen.changed", ({ payload }) => payload.session === session);
      let n = 0;
      const heard: number[] = [];
      const ask = async (what: "read" | "watch", value: string) => {
        n += 1;
        const asked = n;
        await send({ messages: [{ n, type: "change", id: what, seen: 1, value }] });
        const { payload } = await events.next("screen.changed", ({ payload: { session: of, update } }) => {
          const told = ScreenUpdateSchema.safeParse(update).data;
          const isOwn = of === session && told?.answers === asked;
          return isOwn && ["read", "changes"].includes(told.elements?.[0]?.id ?? "");
        });
        heard.push(asked);
        const [element] = ScreenUpdateSchema.parse(payload.update).elements ?? [];
        return element?.type === "text" ? (JSON.parse(element.text) as unknown) : undefined;
      };
      return {
        read: (name: string) => ask("read", name),
        watch: (...names: string[]) => ask("watch", JSON.stringify(names)),
        see: (seen: boolean) => send({ seen }),
        heard,
        close: () => events.close(),
      };
    };

    it("are read in part and as text, and one that is not there is told", async () => {
      const screen = await opened();
      await writeFile(file("read.txt"), "hello");
      expect(await screen.read("read.txt")).toEqual({ size: 5, text: "el", encoding: "utf8", all: "hello" });
      // Past the end there are no bytes, and that is no failure.
      await writeFile(file("read.txt"), "h");
      expect(await screen.read("read.txt")).toEqual({ size: 1, text: "", encoding: "utf8", all: "h" });
      expect(await screen.read("missing.txt")).toEqual({ refused: "notFound" });
      await writeFile(file("read.txt"), Buffer.from("caf\xe9", "latin1"));
      expect(await screen.read("read.txt")).toMatchObject({ encoding: "windows1252", all: "café" });
      screen.close();
    });

    it("are no folders", async () => {
      const screen = await opened();
      await mkdir(file("folder"));
      expect(await screen.read("folder")).toEqual({ refused: "invalidInput" });
      await screen.see(true);
      expect(await screen.watch("folder")).toEqual({ folder: "invalidInput" });
      screen.close();
    });

    it("are told when they grow, vanish, come back and are replaced", async () => {
      const screen = await opened();
      await screen.see(true);
      const next = () => screen.watch("log.txt", "later.txt");
      // Each file is told as soon as it was looked at, so the two come in one answer or in two.
      const first: object = Object(await next()) as object;
      if (Object.keys(first).length < 2) Object.assign(first, await next());
      expect(first).toEqual({ "log.txt": 3, "later.txt": "notFound" });

      const grown = next();
      await appendFile(file("log.txt"), " two");
      expect(await grown).toEqual({ "log.txt": 7 });
      const gone = next();
      await rm(file("log.txt"));
      expect(await gone).toEqual({ "log.txt": "notFound" });
      const back = next();
      await writeFile(file("new.txt"), "back");
      await rename(file("new.txt"), file("log.txt"));
      expect(await back).toEqual({ "log.txt": 4 });

      // Another file of the same size and time.
      const { atime, mtime } = await stat(file("log.txt"));
      await writeFile(file("new.txt"), "BACK");
      await utimes(file("log.txt"), atime, new Date(Math.floor(mtime.getTime())));
      await utimes(file("new.txt"), atime, new Date(Math.floor(mtime.getTime())));
      const replaced = next();
      await rename(file("new.txt"), file("log.txt"));
      expect(await replaced).toEqual({ "log.txt": 4 });
      screen.close();
    });

    it("are looked at only while the user sees the screen, and then what changed is told once", async () => {
      const screen = await opened();
      await writeFile(file("hidden.txt"), "1");
      await screen.see(false);
      // What the screen opens it learns also then.
      expect(await screen.watch("hidden.txt")).toEqual({ "hidden.txt": 1 });
      const later = screen.watch("hidden.txt");
      await writeFile(file("hidden.txt"), "22");
      await setTimeout(2_500);
      await writeFile(file("hidden.txt"), "333");
      expect(screen.heard).toEqual([1]);
      await screen.see(true);
      expect(await later).toEqual({ "hidden.txt": 3 });
      screen.close();
    });

    it("are refused without the permission", async () => {
      const screen = await opened(`${id}-blind`);
      expect(await screen.read("log.txt")).toEqual({ refused: "permissionDenied" });
      expect(await screen.watch("log.txt")).toEqual({ "log.txt": "permissionDenied" });
      screen.close();
    });
  },
);
