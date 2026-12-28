// @vitest-environment happy-dom

import type { ViewerData } from "@fdash-app/web-core";
import { cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { TextSource, viewerRights } from "../../infrastructure/text-logic/text-source.ts";
import { renderWithApp } from "../../test-support/render.tsx";
import { ViewersProvider, type ViewersView } from "../viewers/viewers-context.ts";
import type { OpenText } from "./open-texts.ts";
import { type TextCode, useOpenText } from "./use-open-text.ts";

afterEach(cleanup);

const data: ViewerData = {
  viewerId: "text-viewer.text",
  path: { rootId: "media", segments: ["notes.txt"] },
  state: null,
  opener: null,
};

function Shown({ load }: { readonly load: () => Promise<TextCode> }) {
  const { opened, failure } = useOpenText(load, "tab", data);
  if (failure === undefined) return <output>{opened?.text.key}</output>;
  return (
    <p role="alert">
      {failure.why}
      <input type="checkbox" aria-label="Retry" onChange={failure.retry} />
    </p>
  );
}

it("says that the code did not load, as after an update, and Retry loads it again", async () => {
  const text = { key: "one", session: { tell: vi.fn() } } as unknown as OpenText;
  const code: TextCode = {
    openText: async () => text,
    TextLogic: { prepare: () => undefined },
    TextSource,
    viewerRights,
  };
  let isThere = false;
  const load = async () => {
    if (!isThere) throw new Error("no such file");
    return code;
  };
  renderWithApp(
    <ViewersProvider value={{} as ViewersView}>
      <Shown load={load} />
    </ViewersProvider>,
    { getPluginSettings: async () => ({ ok: false, error: { kind: "network", message: "none" } }) },
  );
  expect((await screen.findByRole("alert")).textContent).toContain("Error: no such file");
  isThere = true;
  fireEvent.click(screen.getByRole("checkbox", { name: "Retry" }));
  await vi.waitFor(() => expect(screen.getByRole("status").textContent).toBe("one"));
});
