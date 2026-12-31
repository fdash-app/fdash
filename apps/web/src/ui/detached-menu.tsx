import type { PluginDto } from "@fdash-app/contracts";
import { type FrameMenu, Menu, type MenuAnchor } from "@fdash-app/ui-kit";
import {
  type AppRoot,
  type CommandRegistry,
  commandLook,
  DETACHED_MENU_STATE,
  type Keymap,
  type TabState,
  tabIcon,
  tabIconSvg,
  tabName,
} from "@fdash-app/web-core";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import type { DetachedContext } from "../features/windows/detached-commands.ts";
import { drawnMenu } from "./drawn-menu.ts";

export interface DetachedMenuDeps {
  readonly tab: TabState;
  readonly plugins: readonly PluginDto[];
  readonly roots: readonly AppRoot[];
  readonly registry: CommandRegistry<DetachedContext>;
  readonly context: () => DetachedContext;
  readonly keymap: Keymap;
  readonly run: (commandId: string) => void;
}

/** The menu of the tab in a window of its own: the same one, with what this window can do (web-core `TAB_MENU`). */
export function useDetachedMenu(deps: DetachedMenuDeps): {
  /** Its button in the title bar, whoever draws the rest of that. */
  readonly button: FrameMenu;
  readonly menu: ReactNode;
} {
  const { t } = useTranslation();
  const { tab, plugins, roots, registry, context, keymap, run } = deps;
  const [anchor, setAnchor] = useState<MenuAnchor | null>(null);
  const svg = tabIconSvg(tab, plugins);
  const items = () => {
    const now = context();
    return drawnMenu(
      t,
      "tab",
      {
        ...DETACHED_MENU_STATE,
        has: (id) => registry.isOffered(id, context()),
        isEnabled: (id) => registry.isEnabled(id, now),
        lookOf: (id) => commandLook(registry.get(id), id),
      },
      keymap,
    );
  };
  return {
    button: {
      label: t("viewers.menu"),
      icon: { name: tabIcon(tab), ...(svg === undefined ? {} : { svg }) },
      expanded: anchor !== null,
      onOpen: setAnchor,
    },
    menu:
      anchor === null ? null : (
        <Menu
          label={t("tabMenu.title", { name: tabName(tab, { roots, rootsLabel: t("panel.roots") }) })}
          items={items()}
          onSelect={run}
          onClose={() => setAnchor(null)}
          backLabel={(name) => t("menus.backFrom", { name })}
          anchor={anchor}
        />
      ),
  };
}
