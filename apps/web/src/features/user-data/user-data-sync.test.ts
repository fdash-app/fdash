import { ActionBarOrderSchema, defineUserData, VfsPathSchema } from "@fdash-app/contracts";
import type { CoreClient } from "@fdash-app/web-core";
import { QueryClient } from "@tanstack/react-query";
import { describe, expect, it, vi } from "vitest";
import { userDataAccess } from "./user-data-sync.ts";

const NOTES = defineUserData({
  key: "notes",
  shape: "document",
  // Any contract schema serves: web-core and the app do not depend on zod.
  schema: ActionBarOrderSchema,
  schemaVersion: 1,
  limits: {},
  empty: { browsing: [], selection: [] },
});
const SETS = defineUserData({
  key: "sets",
  shape: "collection",
  schema: VfsPathSchema,
  schemaVersion: 1,
  limits: {},
});

const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("per-user data kept current for modules", () => {
  it("loads a document while watched, shows the empty value before and saves changes", async () => {
    let stored = { revision: 0, value: { browsing: [] as string[], selection: [] as string[] } };
    const client = {
      getUserData: async () => ({ ok: true, value: { shape: "document", key: "notes", ...stored } }),
      saveUserDocument: async ({
        body: { value },
        revision,
      }: {
        body: { value: typeof stored.value };
        revision: number;
      }) => {
        stored = { revision: revision + 1, value };
        return { ok: true, value: { shape: "document", key: "notes", ...stored } };
      },
    } as unknown as CoreClient;
    const notes = userDataAccess(client, new QueryClient()).document(NOTES);
    expect(notes.value).toEqual({ browsing: [], selection: [] });
    const listener = vi.fn();
    const stop = notes.subscribe(listener);
    await settle();
    expect(await notes.change((value) => ({ ...value, browsing: ["a"] }))).toBeNull();
    expect(notes.value).toEqual({ browsing: ["a"], selection: [] });
    expect(listener).toHaveBeenCalled();
    stop();
  });

  /** A store that answers each save a task later and refuses a stale revision, as the core does. */
  function slowStore() {
    let stored = { revision: 1, value: { browsing: [] as string[], selection: [] as string[] } };
    const document = () => ({ ok: true, value: { shape: "document", key: "notes", ...stored } });
    const store = {
      saves: 0,
      failing: new Set<number>(),
      outside: (name: string) => {
        stored = { revision: stored.revision + 1, value: { ...stored.value, selection: [name] } };
      },
      value: () => stored.value,
      client: {
        getUserData: async () => document(),
        saveUserDocument: async (call: { body: { value: typeof stored.value }; revision: number }) => {
          store.saves += 1;
          const nth = store.saves;
          await settle();
          if (store.failing.has(nth)) return { ok: false, error: { kind: "network", message: "off" } };
          if (call.revision !== stored.revision) {
            return { ok: false, error: { kind: "api", code: "CONFLICT", message: "changed" } };
          }
          stored = { revision: stored.revision + 1, value: call.body.value };
          return document();
        },
      } as unknown as CoreClient,
    };
    return store;
  }
  const add = (name: string) => (value: { browsing: readonly string[]; selection: readonly string[] }) => ({
    selection: [...value.selection],
    browsing: [...value.browsing, name],
  });

  it("saves changes made at once one after another, through any object of the key", async () => {
    const store = slowStore();
    const queries = new QueryClient();
    const access = userDataAccess(store.client, queries);
    const [first, second] = [access.document(NOTES), access.document(NOTES)];
    const changes = [first.change(add("a")), second.change(add("b")), first.change(add("c"))];
    expect(await Promise.all(changes)).toEqual([null, null, null]);
    expect(store.value().browsing).toEqual(["a", "b", "c"]);
    expect(store.saves).toBe(3);
  });

  it("goes on after a change that fails", async () => {
    const store = slowStore();
    store.failing.add(2);
    const notes = userDataAccess(store.client, new QueryClient()).document(NOTES);
    const errors = await Promise.all(["a", "b", "c"].map((name) => notes.change(add(name))));
    expect(errors.map((error) => error?.kind ?? null)).toEqual([null, "network", null]);
    expect(store.value().browsing).toEqual(["a", "c"]);
  });

  it("still makes a change again on what another device saved in between", async () => {
    const store = slowStore();
    const notes = userDataAccess(store.client, new QueryClient()).document(NOTES);
    const changes = [notes.change(add("a")), notes.change(add("b"))];
    await changes[0];
    store.outside("theirs");
    expect(await Promise.all(changes)).toEqual([null, null]);
    expect(store.value()).toEqual({ browsing: ["a", "b"], selection: ["theirs"] });
  });

  it("does not let a reload that began before a save put the older value back", async () => {
    const store = slowStore();
    const queries = new QueryClient();
    const notes = userDataAccess(store.client, queries).document(NOTES);
    const stop = notes.subscribe(() => undefined);
    await settle();
    // The reload reads now and answers after the save.
    const early = await store.client.getUserData({ params: { key: "notes" } });
    let answer: () => void = () => undefined;
    const late = new Promise<void>((resolve) => {
      answer = resolve;
    });
    vi.spyOn(store.client, "getUserData").mockImplementationOnce(async () => {
      await late;
      return early;
    });
    const reload = queries.invalidateQueries({ queryKey: ["userData", "notes"] });
    expect(await notes.change(add("a"))).toBeNull();
    answer();
    await reload;
    expect(notes.value.browsing).toEqual(["a"]);
    stop();
  });

  it("lists a collection's items and reloads them after a change", async () => {
    const items = [{ id: "a", revision: 1, updatedAt: 0, value: { rootId: "media", segments: [] } }];
    const getUserData = vi.fn(async () => ({ ok: true, value: { shape: "collection", key: "sets", items } }));
    const saveUserDataItem = vi.fn(async () => ({ ok: true, value: items[0] }));
    const client = { getUserData, saveUserDataItem } as unknown as CoreClient;
    const sets = userDataAccess(client, new QueryClient()).collection(SETS);
    const stop = sets.subscribe(() => undefined);
    await settle();
    expect(sets.items.map((item) => item.value.rootId)).toEqual(["media"]);
    const backup = { rootId: "backup", segments: [] };
    expect(await sets.save("b", backup)).toBeNull();
    expect(saveUserDataItem).toHaveBeenCalledWith({
      params: { key: "sets", id: "b" },
      body: { value: backup },
    });
    await settle();
    expect(getUserData).toHaveBeenCalledTimes(2);
    stop();
  });
});
