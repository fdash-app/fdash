import type { ConflictPolicyDto, VfsPathDto } from "@fdash-app/contracts";
import { Menu, Modal } from "@fdash-app/ui-kit";
import {
  type AppLocation,
  type AppRoot,
  activeTab,
  allTabs,
  type CommandRegistry,
  commandTitle,
  groupedTitle,
  type Keymap,
  pluginBarCommandIds,
  type SelectionInfo,
  tabFolders,
  tabName,
} from "@fdash-app/web-core";
import type { TFunction } from "i18next";
import type { useFileActions } from "../features/files/use-file-actions.ts";
import type { useFolderPicker } from "../features/folder-picker/use-folder-picker.ts";
import type { Formatters } from "../features/panel/format.ts";
import type { ActionBarState } from "../features/shell/use-action-bar.ts";
import type { RunExtra } from "../features/shell/use-shell-context.ts";
import type { useShellDialogActions } from "../features/shell/use-shell-dialog-actions.ts";
import type { useShellMenus } from "../features/shell/use-shell-menus.ts";
import type { Modules } from "../modules/index.ts";
import { AboutDialog } from "./about-dialog.tsx";
import { type AppContext, menuItems, menuState, menuTitle, type ShellMenu } from "./app-shell-parts.ts";
import { iconOf } from "./command-icon.ts";
import { FileDialogs } from "./file-action-dialog.tsx";
import { FolderPicker } from "./folder-picker.tsx";
import { InfoSheet } from "./info-sheet.tsx";
import { PlacesView } from "./places-view.tsx";
import type { PluginsPageModules } from "./settings/plugins-page.tsx";
import { SettingsWindow } from "./settings/settings-window.tsx";

export interface ShellDialogsProps {
  readonly t: TFunction;
  readonly registry: CommandRegistry<AppContext>;
  readonly commandContext: AppContext;
  /** Whether the clipboard offers a paste (the app shell asks it once). */
  readonly canPaste: boolean;
  readonly run: (commandId: string, extra?: RunExtra) => void;
  readonly keymap: Keymap;
  /** The phone's action bar lists and slots (what More lists follows them). */
  readonly actionBar: ActionBarState;
  readonly menu: ShellMenu | null;
  readonly onMenuClose: () => void;
  readonly files: ReturnType<typeof useFileActions>;
  readonly defaultPolicy: ConflictPolicyDto;
  readonly picker: ReturnType<typeof useFolderPicker>;
  readonly roots: readonly AppRoot[];
  readonly locations: readonly AppLocation[];
  /** What modules add to the places view and the folder picker, and the menus they have open. */
  readonly modules: Pick<
    Modules,
    "placesSections" | "folderGroups" | "overlays" | "fileTypesSections" | "settingsPages"
  > &
    PluginsPageModules;
  readonly onOpenFolder: (path: VfsPathDto) => void;
  /** The settings and About. */
  readonly dialogs: ReturnType<typeof useShellDialogActions>;
  /** The properties shown (`selection.info`), or `null`. */
  readonly info: SelectionInfo | null;
  readonly formats: Formatters;
  readonly onInfoClose: () => void;
}

/** Whether one of the shell's own dialogs or menus is open (`ShellDialogs`; file dialogs aside). */
export function shellDialogOpen(
  open: Pick<ShellDialogsProps, "picker" | "dialogs"> & {
    readonly modules: Pick<Modules, "overlayOpen">;
    readonly menus: Pick<ReturnType<typeof useShellMenus>, "menu" | "info" | "unsaved">;
  },
): boolean {
  return (
    open.modules.overlayOpen() ||
    open.menus.menu !== null ||
    open.picker.request !== null ||
    open.dialogs.open !== null ||
    open.menus.info !== null ||
    open.menus.unsaved !== null
  );
}

/**
 * The dialogs and menus of the shell. The user opens one at a time; the settings may come over another when a window with a tab asks
 * for them. The one that came last then has the focus and Escape, and the other goes on after it.
 */
export function ShellDialogs(props: ShellDialogsProps) {
  const { t, menu, commandContext: context, dialogs } = props;
  const workspace = context.workspace;
  const openTabs = tabFolders(allTabs(workspace));
  const { canPaste } = props;
  const { registry } = props;
  // Read anew each time: the registry stays the same object while plugins add and remove their commands.
  const commands = registry.all().map((command) => ({
    id: command.id,
    title: groupedTitle(t, command, command.id),
    ...(command.shortcutGroup === undefined ? {} : { group: command.shortcutGroup }),
  }));
  const open = (path: VfsPathDto) => {
    props.onMenuClose();
    props.onOpenFolder(path);
  };
  // The file menu acts on the selection or on the cursor row alone (a menu on an unmarked row).
  const scope = menu !== null && "scope" in menu && menu.scope !== undefined ? { menuScope: menu.scope } : {};
  return (
    <>
      <FileDialogs files={props.files} defaultPolicy={props.defaultPolicy} />
      {props.modules.overlays()}
      {menu === null ? null : menu.kind === "places" ? (
        <Modal title={t("places.title")} onClose={props.onMenuClose}>
          <PlacesView
            locations={props.locations}
            onOpen={open}
            sections={props.modules.placesSections({ open, done: props.onMenuClose })}
          />
        </Modal>
      ) : (
        <Menu
          label={
            menu.kind === "tab"
              ? t("tabMenu.title", {
                  name: tabName(activeTab(workspace), {
                    roots: props.roots,
                    rootsLabel: t("panel.roots"),
                  }),
                })
              : menuTitle(t, menu.kind, menuState(props.registry, context, canPaste, props.actionBar))
          }
          items={menuItems(
            t,
            menu.kind,
            props.registry,
            { ...context, ...scope },
            canPaste,
            props.keymap,
            props.actionBar,
          )}
          onSelect={(commandId) => props.run(commandId, scope)}
          onClose={props.onMenuClose}
          backLabel={(name) => t("menus.backFrom", { name })}
          {...(menu.anchor === undefined ? {} : { anchor: menu.anchor })}
        />
      )}
      {props.picker.request === null ? null : (
        <FolderPicker
          request={props.picker.request}
          openTabs={openTabs}
          locations={props.locations}
          groups={props.modules.folderGroups()}
          onChoose={props.picker.finish}
          onCancel={() => props.picker.finish(null)}
        />
      )}
      {dialogs.open === "settings" ? (
        <SettingsWindow
          key={dialogs.timesOpened}
          startsWith={dialogs.settingsOf}
          onClose={dialogs.close}
          commands={commands}
          keymap={props.keymap}
          actionBar={{
            slots: props.actionBar.slots,
            canPaste,
            titleOf: (commandId) => commandTitle(t, props.registry.get(commandId), commandId),
            iconOf: (commandId) => iconOf(props.registry.get(commandId)),
            pluginCommandIds: pluginBarCommandIds(props.registry.all()),
            registered: (commandId) => props.registry.isOffered(commandId, context),
          }}
          input={context.input}
          roots={props.roots}
          locations={props.locations}
          pickFolder={props.picker.pick}
          pickFiles={dialogs.pickFiles}
          notify={dialogs.notify}
          modules={props.modules}
          formats={props.formats}
          desktopVersion={dialogs.desktopVersion}
        />
      ) : null}
      {dialogs.open === "about" ? (
        <AboutDialog onClose={dialogs.close} desktopVersion={dialogs.desktopVersion} />
      ) : null}
      {props.info === null ? null : (
        <InfoSheet info={props.info} formats={props.formats} onClose={props.onInfoClose} />
      )}
    </>
  );
}
