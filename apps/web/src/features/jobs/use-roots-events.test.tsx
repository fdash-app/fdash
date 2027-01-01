// @vitest-environment happy-dom
import type { CoreClient, CoreSignal } from "@fdash-app/web-core";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, renderHook } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { CoreClientProvider } from "../core-client-context.tsx";
import { useRootsEvents } from "./use-jobs.ts";

/** A window with one detached tab applies no other events than those of the disks (ADR-0066). */
afterEach(cleanup);

describe("the roots of a window with one tab", () => {
  function setup() {
    const listeners = new Set<(signal: CoreSignal) => void>();
    const client = {
      subscribe: (listener: (signal: CoreSignal) => void) => {
        listeners.add(listener);
        return () => listeners.delete(listener);
      },
    } as unknown as CoreClient;
    const queryClient = new QueryClient();
    queryClient.setQueryData(["roots"], { roots: [] });
    queryClient.setQueryData(["settings"], { revision: 1, settings: {} });
    const wrapper = ({ children }: { readonly children: ReactNode }) => (
      <CoreClientProvider client={client}>
        <QueryClientProvider client={queryClient}>{children}</QueryClientProvider>
      </CoreClientProvider>
    );
    const hook = renderHook(() => useRootsEvents(), { wrapper });
    const send = (signal: CoreSignal) => {
      for (const listener of listeners) listener(signal);
    };
    const stale = (key: string) => queryClient.getQueryState([key])?.isInvalidated === true;
    return { listeners, send, stale, hook };
  }

  it("are read again when a disk comes or goes, and after events were missed", async () => {
    for (const signal of [
      { type: "event", message: { seq: 1, type: "roots.changed", version: 1, payload: {} } },
      { type: "resync" },
    ] as const) {
      const { send, stale, listeners, hook } = setup();
      send(signal);
      await vi.waitFor(() => expect(stale("roots")).toBe(true));
      expect(stale("settings")).toBe(false);
      hook.unmount();
      expect(listeners.size).toBe(0);
    }
  });

  it("are left alone by other events", () => {
    const { send, stale } = setup();
    send({ type: "event", message: { seq: 1, type: "plugins.changed", version: 1, payload: {} } });
    expect(stale("roots")).toBe(false);
  });
});
