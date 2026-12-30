import type { RootDto } from "@fdash-app/contracts";
import type { MenuItem, TabStripTab } from "@fdash-app/ui-kit";
import {
  type AllTabsEntry,
  allTabsEntries,
  type TabIcon,
  type TabState,
  tabIcon,
  tabTitles,
} from "@fdash-app/web-core";
import type { TFunction } from "i18next";

/** The kinds' icons a strip draws instead of the name: the roots overview's drive, so its tab is no `/`. */
const STRIP_ICONS: Readonly<Partial<Record<TabIcon, TabStripTab["icon"]>>> = { roots: "root" };

export interface StripLabels {
  /** The name of the roots overview. */
  readonly roots: string;
  /** Said of a tab with unsaved changes. */
  readonly unsaved: string;
  /** What stands between the folders of a long name. */
  readonly separator: string;
}

/**
 * The tabs of one strip as `TabStrip` draws them: each tab's name, or the start and end of its
 * path where the strip has tabs of the same name (web-core `tabTitles`), the roots overview's icon,
 * a close button where the tab may be closed (`canClose`, web-core `canCloseTab`).
 */
export function stripTabs(
  tabs: readonly TabState[],
  roots: readonly RootDto[],
  { roots: rootsLabel, unsaved, separator }: StripLabels,
  canClose: (tabId: string) => boolean,
): TabStripTab[] {
  const titles = tabTitles(tabs, { roots, rootsLabel }, separator);
  return tabs.map((tab, index) => {
    const title = titles[index] ?? { name: "", start: "", middle: "", title: "" };
    const icon = STRIP_ICONS[tabIcon(tab)];
    return {
      id: tab.id,
      label: title.title,
      text: title.name,
      start: title.start,
      middle: title.middle,
      locked: tab.locked,
      closable: canClose(tab.id),
      ...(tab.unsaved === true ? { note: unsaved } : {}),
      ...(icon === undefined ? {} : { icon }),
    };
  });
}

const ENTRY_ICONS = {
  roots: "roots",
  locked: "lock",
  folder: "folder",
  file: "file",
  plugin: "plugin",
} as const;

/**
 * The strip's "All tabs" menu (owner decision 2026-12-22): web-core `allTabsEntries` as menu
 * items, the active tab preferred (marked, and focus starts on it), a locked tab with a lock and
 * "locked" in its name.
 */
export function allTabsMenu(
  t: TFunction,
  tabs: readonly TabState[],
  activeTabId: string,
  roots: readonly RootDto[],
  separator: string,
  label: string = t("panel.allTabs"),
): { readonly label: string; readonly items: readonly MenuItem[] } {
  const says = ({ id, title, locked }: AllTabsEntry) => [
    title,
    ...(locked ? [t("panel.locked")] : []),
    ...(tabs.some((tab) => tab.id === id && tab.unsaved === true) ? [t("panel.unsaved")] : []),
  ];
  const item = (entry: AllTabsEntry): MenuItem => ({
    id: entry.id,
    label: says(entry).join(", "),
    icon: ENTRY_ICONS[entry.icon],
    preferred: entry.active,
  });
  return {
    label,
    items: allTabsEntries(tabs, activeTabId, { roots, rootsLabel: t("panel.roots") }, separator).map(item),
  };
}
