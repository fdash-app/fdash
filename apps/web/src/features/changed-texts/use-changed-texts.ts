import type { PlanDto } from "@fdash-app/contracts";
import { type ChangedTextDeps, ChangedTexts, type Platform } from "@fdash-app/web-core";
import { useCallback, useEffect, useMemo, useState } from "react";
import { useCoreClient } from "../core-client-context.tsx";
import type { PluginOutcomes } from "../plugins/use-plugin-outcomes.ts";
import type { WorkspaceStore } from "../workspace/workspace-store.ts";

/** The texts that are edited in this window, with what they need of the shell. */
export interface ChangedTextsView {
  readonly texts: ChangedTexts;
  /** A name for a view that edits. */
  readonly newView: () => string;
  /** Shows the plan of a save, in the place of the one `before` if that is shown; `false`: another one is, and nothing comes of this one. */
  readonly preview: ChangedTextDeps["preview"];
}

export function useChangedTexts(deps: {
  readonly store: WorkspaceStore;
  readonly platform: Pick<Platform, "newId" | "onLeaving" | "onWindowSignal">;
  readonly showPlan: PluginOutcomes["showPlan"];
}): ChangedTextsView {
  const { store, showPlan } = deps;
  const { newId, onLeaving, onWindowSignal } = deps.platform;
  const client = useCoreClient();
  const [texts] = useState(
    () =>
      new ChangedTexts({
        client,
        unsaved: store.unsaved,
        hasTab: (tabId) => store.hasTab(tabId),
      }),
  );
  useEffect(() => store.subscribe(texts.tabsChanged), [store, texts]);
  useEffect(() => () => texts.closeAll(), [texts]);
  useEffect(
    () =>
      onLeaving({
        isUnsent: () => texts.isAtRisk,
        leave: () => texts.leave(),
        comeBack: () => texts.comeBack(),
      }),
    [texts, onLeaving],
  );
  useEffect(
    () =>
      onWindowSignal((signal) => {
        // A phone may end a page that is out of sight without a word.
        if (signal === "hidden") texts.flush();
        else if (signal !== "blurred") texts.lookAgain();
      }),
    [texts, onWindowSignal],
  );
  const preview = useCallback(
    (plan: PlanDto, before: string | undefined) => {
      if (showPlan(plan, { insteadOf: before })) return true;
      void client.discardPlan({ params: { id: plan.id } });
      return false;
    },
    [client, showPlan],
  );
  return useMemo(() => ({ texts, newView: newId, preview }), [texts, newId, preview]);
}
