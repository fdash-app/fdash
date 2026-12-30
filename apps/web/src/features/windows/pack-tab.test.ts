import type { TabLuggage } from "@fdash-app/contracts";
import { activeTab, NO_LUGGAGE, type PackFailure, switchViewer, type TabCarrier } from "@fdash-app/web-core";
import { expect, it } from "vitest";
import { WorkspaceStore } from "../workspace/workspace-store.ts";
import { packTab } from "./pack-tab.ts";

const PATH = { rootId: "media", segments: ["app.log"] };

function windowWithTab() {
  const store = WorkspaceStore.withTab({
    kindId: "viewer",
    kindData: { viewerId: "log.log", path: PATH, opener: null, state: null },
  });
  const stayed: string[] = [];
  let answer: (luggage: TabLuggage | PackFailure) => void = () => undefined;
  const carrier: TabCarrier = {
    pack: () =>
      new Promise((resolve) => {
        answer = resolve;
      }),
    isFree: () => true,
    stay: (tabId) => stayed.push(tabId),
    release: () => undefined,
    receive: () => undefined,
  };
  return {
    store,
    stayed,
    packed: packTab(carrier, store),
    answer: (left: TabLuggage | PackFailure) => answer(left),
  };
}

it("gives the tab with what came of it", async () => {
  const { stayed, packed, answer } = windowWithTab();
  answer(NO_LUGGAGE);
  expect(await packed).toMatchObject({ tab: { kind: "viewer" }, luggage: NO_LUGGAGE });
  expect(stayed).toEqual([]);
});

it("keeps the tab when its viewer was changed meanwhile: the luggage is that of the one before", async () => {
  const { store, stayed, packed, answer } = windowWithTab();
  const { id } = activeTab(store.getState());
  switchViewer({ workspace: store.getState(), dispatch: store.dispatch }, id, "text.text", false);
  answer(NO_LUGGAGE);
  expect(await packed).toBe("busy");
  expect(stayed).toEqual([id]);
});

it("keeps the tab while its plugin has not answered", async () => {
  const { stayed, packed, answer } = windowWithTab();
  answer("busy");
  expect([await packed, stayed]).toEqual(["busy", []]);
});
