// @vitest-environment happy-dom
import { BackEntryProvider } from "@fdash-app/ui-kit";
import { act, cleanup } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import { renderWithApp } from "../../test-support/render.tsx";
import { PluginInstallDialog } from "./plugin-change-dialogs.tsx";

afterEach(cleanup);

it("takes Back again after it was refused during an install", () => {
  /** What Back runs, the newest last; each is used once. */
  const entries: (() => void)[] = [];
  const add = (onBack: () => void) => {
    entries.push(onBack);
    return () => {
      const at = entries.indexOf(onBack);
      if (at >= 0) entries.splice(at, 1);
    };
  };
  let cancelled = 0;
  const question = (installing: boolean) => (
    <BackEntryProvider addBackEntry={add}>
      <PluginInstallDialog
        staged={{
          token: "staged-token-0001",
          plugin: {
            id: "posters",
            name: "Posters",
            version: "2.0.0",
            permissions: { fs: "none", network: [] },
          },
          expiresAt: 0,
        }}
        installed={undefined}
        error={null}
        installing={installing}
        onConfirm={() => undefined}
        onCancel={() => {
          cancelled += 1;
        }}
      />
    </BackEntryProvider>
  );
  const { rerender } = renderWithApp(question(true));
  for (const _ of [1, 2]) {
    expect(entries).toHaveLength(1);
    act(() => entries.pop()?.());
  }
  expect(cancelled).toBe(0);
  rerender(question(false));
  expect(entries).toHaveLength(1);
  act(() => entries.pop()?.());
  expect(cancelled).toBe(1);
});
