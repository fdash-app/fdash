import type { RootDto } from "@fdash-app/contracts";
import { createTab, DEFAULT_TAB_DEFAULTS } from "@fdash-app/web-core";
import { describe, expect, it } from "vitest";
import { createI18n } from "../i18n/i18n.ts";
import { allTabsMenu, stripTabs } from "./strip-tabs.ts";

const roots: readonly RootDto[] = [
  { path: { rootId: "media", segments: [] }, label: "Media", capabilities: {} as never },
];

const LABELS = { roots: "Locations", unsaved: "not saved", separator: "/" };

describe("the tabs of a strip", () => {
  it("draw the drive for the roots overview and the name for a folder", () => {
    const tabs = [
      createTab("a", null, DEFAULT_TAB_DEFAULTS),
      createTab("b", { rootId: "media", segments: ["Movies"] }, DEFAULT_TAB_DEFAULTS),
    ];
    const [overview, folder] = stripTabs(tabs, roots, LABELS, (id) => id === "b");
    expect(overview).toMatchObject({ id: "a", text: "Locations", icon: "root", closable: false });
    expect(folder).toMatchObject({ id: "b", text: "Movies", closable: true });
    expect(folder).not.toHaveProperty("icon");
  });

  it("say of a tab that its changes are not saved, also in the menu of all tabs", () => {
    const tab = createTab("a", { rootId: "media", segments: ["Movies"] }, DEFAULT_TAB_DEFAULTS);
    const tabs = [
      { ...tab, unsaved: true as const },
      { ...tab, id: "b" },
    ];
    expect(stripTabs(tabs, roots, LABELS, () => true).map(({ note }) => note)).toEqual([
      "not saved",
      undefined,
    ]);
    const { t } = createI18n();
    expect(allTabsMenu(t, tabs, "a", roots, "/").items.map(({ label }) => label)).toEqual([
      "Movies, not saved",
      "Movies",
    ]);
  });
});
