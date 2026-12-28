// @vitest-environment happy-dom

import type { ScreenElementOf } from "@fdash-app/contracts";
import { cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { FakeTextLogic } from "../../test-support/fake-text-logic.ts";
import { renderWithApp } from "../../test-support/render.tsx";
import { loadPart } from "../../ui/text-viewer/load-text-part.ts";
import { ViewersProvider, type ViewersView } from "../viewers/viewers-context.ts";
import { useScreenText } from "./use-screen-text.ts";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const element: ScreenElementOf<"textView"> = {
  type: "textView",
  id: "log",
  label: "Log",
  view: 1,
  source: { from: "file", path: { rootId: "media", segments: ["a.log"] } },
};
const viewers = {
  hasTab: () => true,
  onTabs: () => () => undefined,
  textPlace: () => ({ path: null, byte: 0, keep: () => undefined }),
} as unknown as ViewersView;
const strings = { closed: "closed", broke: (why: string) => `broke: ${why}` };

function Shown({ load }: { readonly load: typeof loadPart }) {
  const { opened, failure } = useScreenText({
    load,
    element,
    tabId: "1",
    pluginId: "logs",
    drawn: undefined,
    plugin: undefined,
    say: ({ key }) => key,
    strings,
  });
  if (failure === undefined) return <output>{opened === undefined ? "none" : "open"}</output>;
  return (
    <p role="alert">
      {failure.why}
      <input type="checkbox" aria-label="Retry" onChange={failure.retry} />
    </p>
  );
}

it("says that the code did not load, as after an update, and Retry loads it again", async () => {
  FakeTextLogic.install();
  let isThere = false;
  const load = async () => {
    if (!isThere) throw new Error("no such file");
    return loadPart();
  };
  renderWithApp(
    <ViewersProvider value={viewers}>
      <Shown load={load} />
    </ViewersProvider>,
  );
  expect((await screen.findByRole("alert")).textContent).toContain("broke: Error: no such file");
  isThere = true;
  fireEvent.click(screen.getByRole("checkbox", { name: "Retry" }));
  await vi.waitFor(() => expect(screen.getByRole("status").textContent).toBe("open"));
});
