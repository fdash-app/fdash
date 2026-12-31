import { EntryRow, SettingSection } from "@fdash-app/ui-kit";
import { type AppLocation, SETTINGS_CATEGORIES } from "@fdash-app/web-core";
import { Fragment } from "react";
import { useTranslation } from "react-i18next";
import type { Formatters } from "../../features/panel/format.ts";
import type { SettingsModulePage } from "../../modules/web-module.ts";
import { AppSettingRows, type AppSettingRowsProps } from "./app-setting-rows.tsx";
import { PluginEntry } from "./plugin-entry.tsx";
import { PluginSettings } from "./plugin-settings.tsx";
import type { PluginsPageModules } from "./plugins-page.tsx";
import { ShortcutsPage, type ShortcutsPageProps } from "./shortcuts-page.tsx";
import type { PluginsPageState } from "./use-plugins-page.ts";
import type { SettingsSaver } from "./use-settings-saver.ts";
import type { SettingsFound } from "./use-settings-search.ts";

export interface SearchResultsProps {
  readonly found: SettingsFound;
  readonly rows: Omit<AppSettingRowsProps, "category" | "only" | "title">;
  readonly shortcuts: Omit<ShortcutsPageProps, "only">;
  readonly plugins: PluginsPageState;
  readonly saver: SettingsSaver;
  readonly modules: Pick<PluginsPageModules, "installedPlugin">;
  readonly formats: Formatters;
  /** The pages of modules, found by their names and by what is on them. */
  readonly added: readonly SettingsModulePage[];
  readonly locations: readonly AppLocation[];
  readonly onOpen: (category: string, pluginId?: string) => void;
}

/** What the search of the settings found: the rows themselves, to change them right here, under their category. */
export function SearchResults({ found, onOpen, ...props }: SearchResultsProps) {
  const { t } = useTranslation();
  const { plugins: page, modules, formats } = props;
  if (found.count === 0) return <p className="pt-4 text-muted-fg">{t("settings.noResults")}</p>;
  const installed = page.plugins.filter((plugin) => found.plugins.has(plugin.id));
  const ofModules = props.added
    .filter(({ id }) => found.counts.has(id))
    .map((one) => (
      <ModulePageResults key={one.id} page={one} {...{ found, onOpen }} locations={props.locations} />
    ));
  const ofApp = SETTINGS_CATEGORIES.filter(({ id }) => found.counts.has(id)).map(
    ({ id, titleKey, hintKey }) => (
      <Fragment key={id}>
        {found.pages.has(id) ? (
          <ul className="m-0 list-none p-0 pt-2">
            <EntryRow
              label={t(titleKey)}
              found={found.pages.get(id)}
              description={t(hintKey)}
              open={{ label: t("settings.openPage", { page: t(titleKey) }), onOpen: () => onOpen(id) }}
            />
          </ul>
        ) : null}
        <AppSettingRows {...props.rows} category={id} only={found.rows} title={t(titleKey)} />
        {id === "shortcuts" && found.commands.size > 0 ? (
          <ShortcutsPage {...props.shortcuts} only={found.commands} />
        ) : null}
        {id === "plugins" ? (
          <>
            {installed.length === 0 ? null : (
              <SettingSection title={t("plugins.title")}>
                <ul className="m-0 list-none p-0">
                  {installed.map((plugin) => (
                    <PluginEntry
                      key={plugin.id}
                      plugin={plugin}
                      found={found.plugins.get(plugin.id)}
                      page={page}
                      parts={modules.installedPlugin({ plugin, plugins: page.plugins, formats })}
                      onOpen={() => onOpen("plugins", plugin.id)}
                    />
                  ))}
                </ul>
              </SettingSection>
            )}
            {page.plugins
              .filter((plugin) => found.pluginsWithRows.has(plugin.id))
              .map((plugin) => (
                <PluginSettings
                  key={plugin.id}
                  plugin={plugin}
                  scope={props.rows.settings.scope}
                  saver={props.saver}
                  only={found.rows}
                />
              ))}
          </>
        ) : null}
      </Fragment>
    ),
  );
  return [...ofModules, ...ofApp];
}

/** A module's page as the search found it: the page itself and what is on it, each opening the page. */
function ModulePageResults({
  page,
  found,
  locations,
  onOpen,
}: Pick<SearchResultsProps, "found" | "onOpen"> & {
  readonly page: SettingsModulePage;
  readonly locations: SearchResultsProps["locations"];
}) {
  const { t } = useTranslation();
  const open = { label: t("settings.openPage", { page: page.title }), onOpen: () => onOpen(page.id) };
  const items = (page.items?.(locations) ?? []).filter(({ id }) => found.items.has(`${page.id}/${id}`));
  return (
    <SettingSection title={page.title}>
      <ul className="m-0 list-none p-0">
        {found.pages.has(page.id) ? (
          <EntryRow label={page.title} found={found.pages.get(page.id)} description={page.hint} open={open} />
        ) : null}
        {items.map(({ id, label }) => (
          <EntryRow key={id} label={label} found={found.items.get(`${page.id}/${id}`)} open={open} />
        ))}
      </ul>
    </SettingSection>
  );
}
