// @vitest-environment happy-dom
import type { PlanDto } from "@fdash-app/contracts";
import { type CoreClient, OpenDialogs } from "@fdash-app/web-core";
import { act, cleanup } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { createI18n } from "../../i18n/i18n.ts";
import { renderHookWithApp } from "../../test-support/render.tsx";
import { usePlanPreview } from "../plugins/use-plan-preview.ts";
import type { WorkspaceStore } from "../workspace/workspace-store.ts";
import { useChangedTexts } from "./use-changed-texts.ts";

afterEach(cleanup);

const plan = (id: string): PlanDto => ({
  id,
  title: 'Save "a.txt"',
  origin: { kind: "plugin", pluginId: "editor" },
  operations: [],
  conflictPolicy: "skip",
  requiresConfirmation: true,
});

it("the plan of a save that is asked for again stays or gives way to the newer one, and only a foreign one is discarded", () => {
  const { t } = createI18n();
  const discardPlan = vi.fn(async () => ({ ok: true, value: null }));
  const dialogs = new OpenDialogs(() => () => undefined);
  const nothing = () => () => undefined;
  const store = { unsaved: { tell: vi.fn() }, hasTab: () => true, subscribe: nothing };
  const platform = { newId: () => "id", onLeaving: nothing, onWindowSignal: nothing };
  const { result } = renderHookWithApp(
    () => {
      const plans = usePlanPreview(t, vi.fn(), vi.fn(), dialogs);
      const { showPlan } = plans;
      const changed = useChangedTexts({ store: store as unknown as WorkspaceStore, platform, showPlan });
      return { shown: plans.preview?.plan.id, preview: changed.preview };
    },
    { discardPlan } as unknown as Partial<CoreClient>,
  );
  const show = (id: string, before: string | undefined) => {
    let isShown: boolean | undefined;
    act(() => {
      isShown = result.current.preview(plan(id), before);
    });
    return [isShown, result.current.shown];
  };
  expect(show("p1", undefined)).toEqual([true, "p1"]);
  expect(show("p1", "p1")).toEqual([true, "p1"]);
  expect(show("p2", "p1")).toEqual([true, "p2"]);
  expect(discardPlan).not.toHaveBeenCalled();
  expect(show("q1", undefined)).toEqual([false, "p2"]);
  expect(discardPlan.mock.calls).toEqual([[{ params: { id: "q1" } }]]);
});
