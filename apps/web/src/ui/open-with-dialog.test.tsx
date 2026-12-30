// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ViewerQuestion } from "../features/viewers/use-viewer-question.ts";
import { renderWithApp } from "../test-support/render.tsx";
import { OpenWithDialog } from "./open-with-dialog.tsx";

afterEach(cleanup);

const PATH = { rootId: "media", segments: ["notes.txt"] };
const TEXT = {
  id: "text-viewer.text",
  title: "Text",
  pluginId: "text-viewer",
};
const HEX = { ...TEXT, id: "hex.view", title: "Hex", pluginId: "hex" };

const NO_EDITORS: ViewerQuestion["editors"] = { viewers: [], extension: "", chosen: false };

function ask(question: Omit<ViewerQuestion, "path" | "opener" | "editors">, editors = NO_EDITORS) {
  const [choose, download] = [vi.fn(), vi.fn()];
  renderWithApp(
    <OpenWithDialog
      question={{ ...question, editors, path: PATH, opener: "a" }}
      onChoose={choose}
      onDownload={download}
      onClose={() => undefined}
    />,
  );
  return { choose, download };
}

describe("OpenWithDialog", () => {
  it("asks which viewer opens the file and passes on Always use", () => {
    const { choose } = ask({
      name: "notes.txt",
      matches: { viewers: [TEXT, HEX], extension: ".txt", chosen: false },
    });
    const dialog = screen.getByRole("dialog", { name: "Open notes.txt with" });
    fireEvent.click(within(dialog).getByRole("checkbox", { name: "Always use for .txt" }));
    expect(
      within(dialog)
        .getAllByRole("listitem")
        .map((item) => item.textContent),
    ).toEqual(["Text", "Hex", "Download"]);
    fireEvent.click(within(dialog).getByRole("button", { name: "Hex" }));
    expect(choose).toHaveBeenCalledWith(HEX, true);
  });

  it("lists viewers and editors apart, each under its heading, with Download last", () => {
    const editor = { ...TEXT, id: "text-editor.text", title: "Text editor" };
    const { choose } = ask(
      { name: "notes.txt", matches: { viewers: [TEXT], extension: ".txt", chosen: false } },
      { viewers: [editor], extension: ".txt", chosen: false },
    );
    const items = (name: string) =>
      within(screen.getByRole("list", { name }))
        .getAllByRole("listitem")
        .map((item) => item.textContent);
    expect([items("Viewers"), items("Editors")]).toEqual([["Text"], ["Text editor"]]);
    expect(screen.getAllByRole("button").at(-1)?.textContent).not.toBe("Text editor");
    fireEvent.click(screen.getByRole("button", { name: "Text editor" }));
    expect(choose).toHaveBeenCalledWith(editor, false);
  });

  it("offers Download alone for a file no viewer opens, without Always use", () => {
    const { choose, download } = ask({
      name: "film.mkv",
      matches: { viewers: [], extension: ".mkv", chosen: false },
    });
    const dialog = screen.getByRole("dialog", { name: "Open film.mkv with" });
    expect(dialog.textContent).toContain("No viewer opens this file.");
    expect(within(dialog).queryByRole("checkbox")).toBeNull();
    fireEvent.click(within(dialog).getByRole("button", { name: "Download" }));
    expect(download).toHaveBeenCalled();
    expect(choose).not.toHaveBeenCalled();
  });

  it("says a file without an extension cannot be remembered", () => {
    ask({ name: "README", matches: { viewers: [TEXT], extension: "", chosen: false } });
    expect(screen.queryByRole("checkbox")).toBeNull();
    expect(screen.getByRole("dialog").textContent).toContain("cannot be remembered");
  });
});
