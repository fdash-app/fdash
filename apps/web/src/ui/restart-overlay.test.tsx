// @vitest-environment happy-dom
import type { RestartStateDto } from "@fdash-app/contracts";
import type { CoreClient, CoreSignal } from "@fdash-app/web-core";
import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { applySignal } from "../features/jobs/use-jobs.ts";
import { useRestart } from "../features/system/use-restart.ts";
import { renderWithApp } from "../test-support/render.tsx";
import { ReloadBanner } from "./reload-banner.tsx";
import { RestartOverlay } from "./restart-overlay.tsx";

afterEach(cleanup);

/** What the shell shows of a restart. */
function Restarts(props: { readonly onReload: () => void; readonly onReloadAnyway?: () => void }) {
  const { onReload, onReloadAnyway = () => undefined } = props;
  const restart = useRestart(onReload);
  return (
    <>
      <ReloadBanner
        hasRestarted={restart === "stayed"}
        isSuggested={false}
        onReload={onReload}
        onReloadAnyway={onReloadAnyway}
      />
      <RestartOverlay isShown={restart === "covered"} />
    </>
  );
}

const BEFORE: RestartStateDto = { status: "idle", pendingChanges: false, runningJobs: 0, startId: "before" };
const PENDING: RestartStateDto = { ...BEFORE, pendingChanges: true };
const RESTARTING: RestartStateDto = { ...PENDING, status: "restarting", mode: "now", requestedAt: 1 };
const SCHEDULED: RestartStateDto = { ...PENDING, status: "scheduled", mode: "afterJobs", requestedAt: 1 };
const AFTER: RestartStateDto = { ...BEFORE, startId: "after" };
const RESYNC: CoreSignal = { type: "resync" };
const PLUGINS_CHANGED: CoreSignal = {
  type: "event",
  message: { seq: 1, type: "plugins.changed", version: 1, payload: {} },
};
const restartEvent = (state: RestartStateDto): CoreSignal => ({
  type: "event",
  message: { seq: 2, type: "system.restart", version: 1, payload: { state } },
});

/** The overlay with a core whose answers the test gives, in the order they were asked for. */
async function openWith(first: RestartStateDto) {
  const asked: ((state: RestartStateDto) => void)[] = [];
  let reloads = 0;
  let reloadsAnyway = 0;
  const shell = <Restarts onReload={() => (reloads += 1)} onReloadAnyway={() => (reloadsAnyway += 1)} />;
  const { queryClient } = renderWithApp(shell, {
    getRestartState: () =>
      new Promise((resolve) => {
        asked.push((value) => resolve({ ok: true, value }));
      }),
  });
  await waitFor(() => expect(asked.length).toBe(1));
  await act(async () => asked[0]?.(first));
  return {
    /** All of it in one turn, so nothing is drawn in between. */
    hear: (...signals: readonly CoreSignal[]) => {
      for (const signal of signals) applySignal(queryClient, signal);
    },
    /** Every question that waits is answered alike. */
    answer: (state: RestartStateDto) => {
      for (const reply of asked.splice(0)) reply(state);
    },
    settle: () => act(() => new Promise((resolve) => setTimeout(resolve, 20))),
    reloads: () => reloads,
    reloadsAnyway: () => reloadsAnyway,
  };
}

describe("a restart in the shell (brief 11.11)", () => {
  it("covers the app while fdash restarts and reloads once the core answers with a new start", async () => {
    let state: RestartStateDto = {
      status: "restarting",
      mode: "now",
      requestedAt: 1,
      pendingChanges: true,
      runningJobs: 0,
      startId: "before",
    };
    const client: Partial<CoreClient> = { getRestartState: async () => ({ ok: true, value: state }) };
    let reloads = 0;
    renderWithApp(<Restarts onReload={() => (reloads += 1)} />, client);
    const overlay = await screen.findByRole("alertdialog", { name: "Restarting…" });
    // Modal (m6-accessibility L1): it holds the focus while the app cannot be used.
    await waitFor(() => expect(overlay.contains(overlay.ownerDocument.activeElement)).toBe(true));
    expect(reloads).toBe(0);
    state = { status: "idle", pendingChanges: false, runningJobs: 0, startId: "after" };
    // The overlay asks again every second until the new start answers.
    await waitFor(() => expect(reloads).toBe(1), { timeout: 3000 });
  });

  it("shows nothing while no restart runs", async () => {
    const idle: RestartStateDto = { status: "idle", pendingChanges: false, runningJobs: 0, startId: "s" };
    let asked = 0;
    renderWithApp(<Restarts onReload={() => undefined} />, {
      getRestartState: async () => {
        asked += 1;
        return { ok: true, value: idle };
      },
    });
    await waitFor(() => expect(asked).toBe(1));
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  it("reloads also when an answer from before the restart comes right after its event", async () => {
    const core = await openWith(BEFORE);
    await act(async () => {
      core.hear(PLUGINS_CHANGED);
      core.hear(restartEvent(RESTARTING));
      core.answer(PENDING);
    });
    await core.settle();
    expect(screen.queryByRole("alertdialog", { name: "Restarting…" })).not.toBeNull();
    core.hear(RESYNC);
    core.answer(AFTER);
    await core.settle();
    expect(core.reloads()).toBe(1);
    // It is over once: what comes until the page is gone does not load it again.
    core.hear(RESYNC);
    core.answer(AFTER);
    await core.settle();
    expect(core.reloads()).toBe(1);
  });

  it("reloads after a restart it was told of, when the connection was lost before it began", async () => {
    for (const known of [PENDING, SCHEDULED]) {
      const core = await openWith(known);
      core.hear(RESYNC);
      core.answer(AFTER);
      await core.settle();
      expect(core.reloads()).toBe(1);
      cleanup();
    }
  });

  it("goes on after a restart that nobody was told of", async () => {
    const core = await openWith(BEFORE);
    core.hear(RESYNC);
    core.answer(AFTER);
    await core.settle();
    expect(core.reloads()).toBe(0);
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  it("uncovers a page that stays although it was to be loaded again, and offers the reload", async () => {
    const core = await openWith(PENDING);
    core.hear(restartEvent(RESTARTING));
    await core.settle();
    vi.useFakeTimers();
    try {
      core.hear(RESYNC);
      core.answer(AFTER);
      await act(() => vi.advanceTimersByTimeAsync(100));
      expect(core.reloads()).toBe(1);
      // The page goes away now, as a rule: it stays covered until then.
      expect(screen.queryByRole("alertdialog", { name: "Restarting…" })).not.toBeNull();
      // The user chose to stay, to save a text that was not sent.
      await act(() => vi.advanceTimersByTimeAsync(2000));
      expect(screen.queryByRole("alertdialog")).toBeNull();
      expect(core.reloads()).toBe(1);
      const notice = screen.getByRole("status");
      expect(notice.textContent).toContain("fdash has restarted.");
      fireEvent.click(within(notice).getByRole("button", { name: "Reload" }));
      // The user was told to copy the text, so it does not hold the page any more.
      expect([core.reloads(), core.reloadsAnyway()]).toEqual([1, 1]);
    } finally {
      vi.useRealTimers();
    }
  });
});
