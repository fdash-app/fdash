import { USER_SETTINGS_DEFAULTS } from "@fdash-app/contracts";
import { Button, SettingsFrame, type SettingsFramePage } from "@fdash-app/ui-kit";
import {
  type AppLocation,
  type AppRoot,
  type EntryChanges,
  type InputMode,
  type Keymap,
  keymapIn,
  pluginKeymap,
  pluginShortcuts,
  recommendedKeys,
  restartAttention,
  SETTINGS_CATEGORIES,
  type SettingsCategoryId,
  type SettingsTarget,
  type ShortcutCommand,
  type StoredUserSettings,
  settingsTargetOf,
  type UploadFile,
} from "@fdash-app/web-core";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import type { useFolderPicker } from "../../features/folder-picker/use-folder-picker.ts";
import type { Formatters } from "../../features/panel/format.ts";
import { useDeviceKind } from "../../features/settings/device-kind-context.tsx";
import { useSettings } from "../../features/settings/use-settings.ts";
import type { PostMessage } from "../../features/shell/use-status-messages.ts";
import type { Modules } from "../../modules/index.ts";
import { AboutContent } from "../about-content.tsx";
import { actionBarIn } from "./action-bar-in.ts";
import { ActionBarPage, type ActionBarPageProps } from "./action-bar-page.tsx";
import { AppSettingRows } from "./app-setting-rows.tsx";
import { FileTypesPage } from "./file-types-page.tsx";
import { saveActionBar, saveShortcuts } from "./page-saves.ts";
import { PluginSwitch } from "./plugin-entry.tsx";
import { PluginPage } from "./plugin-page.tsx";
import { PluginQuestions, PluginsPage, type PluginsPageModules } from "./plugins-page.tsx";
import { RestartNotice } from "./restart-notice.tsx";
import { type SettingsScope, scopeChoice } from "./scope.ts";
import { SearchResults } from "./search-results.tsx";
import { SaveStatus, StripProblem } from "./settings-strip.tsx";
import { ShortcutsPage } from "./shortcuts-page.tsx";
import { useAppSettings } from "./use-app-settings.ts";
import { useCategoryItems } from "./use-category-items.ts";
import { usePluginsPage } from "./use-plugins-page.ts";
import { type SaveProblem, useSettingsSaver } from "./use-settings-saver.ts";
import { useSettingsSearch } from "./use-settings-search.ts";

export interface SettingsWindowProps {
  readonly onClose: () => void;
  /** The plugin whose page is shown first; without it the first category. */
  readonly startsWith?: string | undefined;
  /** Every command with its translated title, and the keys it has now. */
  readonly commands: readonly ShortcutCommand[];
  readonly keymap: Pick<Keymap, "chordsOf">;
  readonly actionBar: Omit<
    ActionBarPageProps,
    "order" | "changed" | "difference" | "resetText" | "onReset" | "onSave"
  >;
  readonly input: InputMode;
  readonly roots: readonly AppRoot[];
  /** For the pages of modules. */
  readonly locations: readonly AppLocation[];
  readonly pickFolder: ReturnType<typeof useFolderPicker>["pick"];
  /** Lets the user choose the package to install (`Platform.pickFiles`). */
  readonly pickFiles: () => Promise<readonly UploadFile[]>;
  readonly notify: PostMessage;
  readonly modules: PluginsPageModules & Pick<Modules, "fileTypesSections" | "settingsPages">;
  readonly formats: Formatters;
  readonly desktopVersion?: string | undefined;
}

/** The settings before the core has answered. */
const NOT_LOADED: StoredUserSettings = { revision: 0, settings: USER_SETTINGS_DEFAULTS, sets: { phone: {} } };

/**
 * The settings (docs/progress/settings-plan.md): a window that never changes its size, with categories, a search over
 * everything, and one page at a time. Every change is saved at once. What there is to set is web-core's
 * (`settings/view`); this draws it.
 */
export function SettingsWindow(props: SettingsWindowProps) {
  const { t } = useTranslation();
  const { keymap, formats, modules, notify } = props;
  // A module's page is named by its own id.
  const [category, setCategory] = useState<string>(props.startsWith === undefined ? "appearance" : "plugins");
  const [pluginId, setPluginId] = useState<string | null>(props.startsWith ?? null);
  // Where the window is one column wide: whether it shows the page or the list.
  const [onPage, setOnPage] = useState(props.startsWith !== undefined);
  const [query, setQuery] = useState("");
  const [opened] = useState(() => Date.now());
  const saver = useSettingsSaver(notify);
  // It starts with the values this device uses and stays where it was put, whatever page is shown.
  const kind = useDeviceKind();
  const [target, setTarget] = useState<SettingsTarget>(() => settingsTargetOf(kind));
  const scope: SettingsScope = { target, show: setTarget };
  const stored = useSettings().data?.stored ?? NOT_LOADED;
  const examples = useMemo(() => ({ date: formats.date(opened) }), [formats, opened]);
  const settings = useAppSettings(stored, scope, saver, notify, examples);
  const plugins = usePluginsPage(props.pickFiles, notify);
  const ofPlugins = useMemo(() => pluginShortcuts(plugins.plugins), [plugins.plugins]);
  const asked = useMemo(() => recommendedKeys(plugins.plugins), [plugins.plugins]);
  const commands = useMemo(
    (): readonly ShortcutCommand[] => [
      ...props.commands.map((command) => {
        const { [command.id]: recommended } = asked;
        return recommended === undefined ? command : { ...command, recommended };
      }),
      ...ofPlugins.map(({ id, title, screenId, screenTitle }) => ({
        id,
        title,
        screen: { id: screenId, title: screenTitle },
      })),
    ],
    [props.commands, ofPlugins, asked],
  );
  const added = modules.settingsPages();
  const sources = useMemo(
    () => ({
      ...{ commands, chordsOf: keymap.chordsOf, plugins: plugins.plugins, examples },
      ...{ modulePages: added, locations: props.locations },
    }),
    [commands, keymap, plugins.plugins, examples, added, props.locations],
  );
  const found = useSettingsSearch(query, sources);

  const open = (to: string, plugin: string | null = null) => {
    setCategory(to);
    setPluginId(plugin);
    setOnPage(true);
    setQuery("");
  };
  const plugin = category === "plugins" ? plugins.plugins.find((one) => one.id === pluginId) : undefined;
  const rows = {
    ...{ settings, examples },
    ...{ roots: props.roots, pickFolder: props.pickFolder },
  };
  const shortcuts = {
    commands,
    scope,
    keymap: keymapIn(stored, target, pluginKeymap(plugins.plugins)),
    onSave: (changes: EntryChanges<readonly string[]>) => saveShortcuts(t, settings, commands, changes),
  };

  const scoped = {
    scope: scopeChoice(t, scope),
    subtitle: t(`settings.scope.help.${target}`),
  };
  const pageOf = (): SettingsFramePage => {
    if (found !== null) {
      return {
        id: "search",
        title: t("settings.results", { query: query.trim() }),
        subtitle: `${t("settings.resultCount", { count: found.count })}. ${scoped.subtitle}`,
        scope: scoped.scope,
        content: (
          <SearchResults
            {...{ found, rows, shortcuts, plugins, modules, formats, saver, added }}
            locations={props.locations}
            onOpen={(to, one) => open(to, one)}
          />
        ),
      };
    }
    if (plugin !== undefined) {
      const parts = modules.installedPlugin({ plugin, plugins: plugins.plugins, formats });
      return {
        id: `plugin ${plugin.id}`,
        title: plugin.name,
        ...(plugin.description === undefined ? {} : { subtitle: plugin.description }),
        back: { label: t("plugins.back"), onBack: () => setPluginId(null) },
        end: <PluginSwitch plugin={plugin} admin={plugins.admin} />,
        content: <PluginPage {...{ plugin, parts, scope, saver }} page={plugins} />,
      };
    }
    const own = added.find(({ id }) => id === category);
    if (own !== undefined) {
      const { id, title, subtitle, content } = own;
      return { id, title, subtitle, content: content({ locations: props.locations }) };
    }
    const shown = SETTINGS_CATEGORIES.find(({ id }) => id === category);
    const page = { id: category, title: t(shown?.titleKey ?? ""), subtitle: t(shown?.hintKey ?? "") };
    // Every category of the app has its case below.
    switch (category as SettingsCategoryId) {
      case "shortcuts":
        return { ...page, ...scoped, content: <ShortcutsPage {...shortcuts} /> };
      case "actionBar":
        return {
          ...page,
          ...scoped,
          content: (
            <ActionBarPage
              key={target}
              {...props.actionBar}
              {...actionBarIn(t, stored, scope)}
              onReset={() => saveActionBar(t, settings, null)}
              onSave={(move, onEnd) => saveActionBar(t, settings, move, onEnd)}
            />
          ),
        };
      case "fileTypes":
        return {
          ...page,
          ...scoped,
          content: (
            <FileTypesPage
              input={props.input}
              stored={stored}
              rows={rows}
              sections={modules.fileTypesSections()}
            />
          ),
        };
      case "about":
        return {
          ...page,
          content: (
            <div className="pt-4">
              <AboutContent desktopVersion={props.desktopVersion} />
            </div>
          ),
        };
      case "plugins":
        return {
          ...page,
          subtitle: modules.pluginsSubtitles({ plugins: plugins.plugins, formats }) ?? page.subtitle,
          end: (
            <Button onClick={plugins.install} disabled={plugins.admin.uploading}>
              {plugins.admin.uploading ? t("plugins.install.uploading") : t("plugins.install.open")}
            </Button>
          ),
          content: (
            <PluginsPage {...{ modules, formats }} page={plugins} onOpen={(id) => open("plugins", id)} />
          ),
        };
      case "appearance":
      case "files":
      case "input":
        return {
          ...page,
          ...scoped,
          content: <AppSettingRows {...rows} category={category as "appearance" | "files" | "input"} />,
        };
    }
  };

  const items = useCategoryItems({ found, plugins, problems: saver.problems, added });
  const isHere = ({ place }: SaveProblem) =>
    found === null &&
    place.category === category &&
    place.plugin === plugin?.id &&
    (place.target ?? target) === target;
  // One that its row tells needs no more than the "Not saved" of the strip.
  const problem =
    saver.problems.find((one) => isHere(one) && !one.place.hasRow) ??
    saver.problems.find((one) => !isHere(one));
  const showProblem = ({ place }: SaveProblem) => {
    open(place.category, place.plugin);
    if (place.target !== undefined) setTarget(place.target);
  };
  const onPlugins = category === "plugins" && found === null && restartAttention(plugins.restart);

  return (
    <>
      <SettingsFrame
        title={t("settings.title")}
        onClose={props.onClose}
        closeLabel={t("settings.close")}
        search={{
          label: t("settings.search"),
          value: query,
          onChange: setQuery,
          clearLabel: t("settings.searchClear"),
          shortcut: "Ctrl+F",
        }}
        navLabel={t("settings.nav")}
        items={items}
        current={category}
        onSelect={(id) => {
          if (items.some((one) => one.id === id)) open(id);
        }}
        pageOpen={onPage}
        list={{ label: t("settings.back"), onShow: () => setOnPage(false) }}
        page={pageOf()}
        status={<SaveStatus status={saver.status} />}
        notice={
          problem !== undefined ? (
            <StripProblem problem={problem} isHere={isHere(problem)} onShow={() => showProblem(problem)} />
          ) : onPlugins ? (
            <RestartNotice restart={plugins.restart} restartActions={plugins.restartActions} />
          ) : null
        }
      />
      <PluginQuestions page={plugins} modules={modules} formats={formats} />
    </>
  );
}
