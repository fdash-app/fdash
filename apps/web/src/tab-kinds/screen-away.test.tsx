// @vitest-environment happy-dom
import type { ScreenElement } from "@fdash-app/contracts";
import {
  activeTab,
  buildKeymap,
  OpenScreens,
  openViewer,
  type ScreenOption,
  switchViewer,
} from "@fdash-app/web-core";
import { crash, ScreenBench } from "@fdash-app/web-core/testing";
import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { FrameDesk } from "../features/frames/frame-desk.ts";
import { FrameDeskProvider } from "../features/frames/frame-desk-context.ts";
import { ScreensProvider } from "../features/screens/screens-context.ts";
import { ViewersProvider, type ViewersView } from "../features/viewers/viewers-context.ts";
import { WorkspaceStore } from "../features/workspace/workspace-store.ts";
import { renderWithApp } from "../test-support/render.tsx";
import { ScreenTab } from "./screen-view.tsx";

/** What a described screen does while its plugin is away, and how it comes back, with the real client of the screen. */

beforeEach(() => {
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(800);
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const SCREEN = { id: "notes", pluginId: "notes", pluginName: "Notes", pluginVersion: "1" } as ScreenOption;

const remove = (what: string): ScreenElement => ({
  ...{ type: "button", id: "0", label: `Delete ${what}`, confirm: `Delete ${what} for ever?` },
});
const root = (...children: string[]): ScreenElement => ({ type: "screen", id: "root", children });

/** The tab of a screen; the test is the plugin and the core. */
async function show(...elements: ScreenElement[]) {
  const bench = new ScreenBench();
  const store = new WorkspaceStore();
  const { getState: workspace, dispatch, newTabId } = store;
  openViewer(
    { workspace: workspace(), dispatch, newTabId, noteTabMove: () => undefined, layout: "dual" },
    { viewerId: "notes", path: { rootId: "media", segments: ["a.txt"] }, opener: null },
  );
  const tab = activeTab(workspace());
  switchViewer({ workspace: workspace(), dispatch }, tab.id, "notes");
  const open = new OpenScreens(() => bench.client);
  open.keep([{ tabId: tab.id, screen: SCREEN, isShown: true }]);
  await bench.settle();
  const draw = (session: string, ...drawn: ScreenElement[]) =>
    act(async () => {
      bench.tell(session, { update: { version: 1, answers: 0, whole: true, elements: drawn } });
      await bench.settle();
    });
  await draw("s1", ...elements);
  const context = {
    screenOf: () => SCREEN,
    open,
    input: "fine" as const,
    splits: { shares: {}, onMoved: () => undefined },
    keymap: buildKeymap({}),
  };
  renderWithApp(
    <FrameDeskProvider value={new FrameDesk()}>
      <ScreensProvider value={context}>
        <ViewersProvider value={{ commandOn: () => undefined } as unknown as ViewersView}>
          <ScreenTab
            tab={activeTab(workspace())}
            form="panel"
            active
            focusToken={0}
            name="a.txt"
            screen={SCREEN}
            buttons={[]}
            icon="file"
          />
        </ViewersProvider>
      </ScreensProvider>
    </FrameDeskProvider>,
  );
  const pass = (ms: number) => act(() => bench.pass(ms));
  const end = (session: string) => act(async () => bench.tell(session, { ended: { error: crash(100) } }));
  return {
    bench,
    draw,
    pass,
    end,
    /** Its plugin ends until fdash tries no more; the next session is the sixth. */
    giveUp: async () => {
      for (let attempt = 1; attempt <= 5; attempt += 1) {
        await end(`s${attempt}`);
        if (attempt < 5) await pass(5_000);
      }
    },
  };
}

type Shown = Awaited<ReturnType<typeof show>>;
const press = (name: string) => act(async () => void fireEvent.click(screen.getByRole("button", { name })));

it.each([
  {
    by: "itself",
    back: async ({ end, pass, draw }: Shown) => {
      await end("s1");
      await pass(500);
      await draw("s2", remove("b"), root("0"));
    },
  },
  ...["Retry", "Begin anew"].map((by) => ({
    by,
    back: async ({ giveUp, draw, bench }: Shown) => {
      bench.state = { step: 2 };
      await giveUp();
      const dialog = within(screen.getByRole("alertdialog", { name: "Delete a" }));
      await act(async () => {
        fireEvent.click(dialog.getByRole("button", { name: by }));
        await bench.settle();
      });
      await draw("s6", remove("b"), root("0"));
    },
  })),
])("closes a question that a plugin back by $by never asked", async ({ back }) => {
  const shown = await show(remove("a"), root("0"));
  await press("Delete a");
  await back(shown);
  expect(screen.getByRole("button", { name: "Delete b" })).toBeTruthy();
  expect(screen.queryByRole("alertdialog")).toBeNull();
  expect(screen.getByRole("alert").textContent).toContain("“Delete a” was not done");
  expect(shown.bench.said).toEqual([]);
});

it("closes a question of another session also when the button looks the same", async () => {
  const { bench, end, pass, draw } = await show(remove("a"), root("0"));
  await press("Delete a");
  await end("s1");
  await pass(500);
  await draw("s2", remove("a"), root("0"));
  expect(screen.queryByRole("alertdialog")).toBeNull();
  expect(bench.said).toEqual([]);
});
