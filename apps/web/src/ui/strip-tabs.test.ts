import type { RootDto } from "@fdash-app/contracts";
import { createTab, DEFAULT_TAB_DEFAULTS } from "@fdash-app/web-core";
import { describe, expect, it } from "vitest";
import { createI18n } from "../i18n/i18n.ts";
import { allTabsMenu, stripTabs } from "./strip-tabs.ts";

const roots: readonly RootDto[] = [
  { path: { rootId: "media", segments: [] }, label: "Media", capabilities: {} as never },
];

const LABELS = { roots: "Locations", unsaved: "not saved", separator: "/", removable: "removable disk" };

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

  it("mark a tab whose folder is on a disk that is taken out, also in the menu of all tabs", () => {
    const stick = { path: { rootId: "usb-1a2b3c4d", segments: [] }, label: "E:", kind: "removable" as const };
    const all = [...roots, { ...stick, capabilities: {} as never }];
    const tabs = [
      createTab("a", { rootId: "usb-1a2b3c4d", segments: ["Photos"] }, DEFAULT_TAB_DEFAULTS),
      createTab("b", { rootId: "media", segments: ["Movies"] }, DEFAULT_TAB_DEFAULTS),
    ];
    const [photos, movies] = stripTabs(tabs, all, LABELS, () => true);
    expect(photos?.mark).toEqual({ icon: "removable", label: "removable disk" });
    expect(movies).not.toHaveProperty("mark");
    const { t } = createI18n();
    const items = allTabsMenu(t, tabs, "a", all, "/").items;
    expect(items.map(({ label, icon }) => [label, icon])).toEqual([
      ["Photos, removable disk", "removableDisk"],
      ["Movies", "folder"],
    ]);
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
