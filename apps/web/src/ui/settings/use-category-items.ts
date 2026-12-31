import type { SettingsFrameItem } from "@fdash-app/ui-kit";
import { restartAttention, SETTINGS_CATEGORIES, type SettingsCategoryId } from "@fdash-app/web-core";
import { useTranslation } from "react-i18next";
import { useAboutVersions } from "../../features/about/use-about.ts";
import type { SettingsModulePage } from "../../modules/web-module.ts";
import type { usePluginsPage } from "./use-plugins-page.ts";
import type { SaveProblem } from "./use-settings-saver.ts";
import type { useSettingsSearch } from "./use-settings-search.ts";

export interface CategoryItemsState {
  /** What the search found; `null` while nothing is searched. */
  readonly found: ReturnType<typeof useSettingsSearch>;
  readonly plugins: ReturnType<typeof usePluginsPage>;
  readonly problems: readonly SaveProblem[];
  /** The pages of modules, listed before the categories that are not the app's settings. */
  readonly added: readonly SettingsModulePage[];
}

/** The list of the settings' categories: each with its hint, what the search found in it and what wants attention. */
export function useCategoryItems({
  found,
  plugins,
  problems,
  added,
}: CategoryItemsState): readonly SettingsFrameItem[] {
  const { t } = useTranslation();
  const versions = useAboutVersions();
  const hints: Partial<Record<SettingsCategoryId, string>> = {
    plugins: [
      t("plugins.installedCount", { count: plugins.plugins.length }),
      ...(plugins.offers.updates.length === 0
        ? []
        : [t("plugins.updateCount", { count: plugins.offers.updates.length })]),
    ].join(", "),
    ...(versions.core === undefined ? {} : { about: t("plugins.version", { version: versions.core }) }),
  };
  const attention = restartAttention(plugins.restart)
    ? t("plugins.restart.notice")
    : plugins.offers.updates.length > 0
      ? t("plugins.updateCount", { count: plugins.offers.updates.length })
      : undefined;
  const unsaved = new Set(problems.map(({ place }) => place.category));
  const items = SETTINGS_CATEGORIES.map((one): SettingsFrameItem => {
    const count = found?.counts.get(one.id);
    return {
      id: one.id,
      label: t(one.titleKey),
      hint: hints[one.id] ?? t(one.hintKey),
      icon: one.icon,
      ...("separated" in one ? { separated: true } : {}),
      ...(count === undefined ? {} : { found: { count, label: t("settings.resultCount", { count }) } }),
      ...(unsaved.has(one.id)
        ? { attention: t("settings.notSaved") }
        : one.id === "plugins"
          ? { attention }
          : {}),
    };
  });
  const separate = SETTINGS_CATEGORIES.findIndex((one) => "separated" in one);
  const ofModules = added.map(({ id, title, hint, icon }) => {
    const count = found?.counts.get(id);
    return {
      ...{ id, label: title, hint, icon },
      ...(count === undefined ? {} : { found: { count, label: t("settings.resultCount", { count }) } }),
    };
  });
  return items.toSpliced(separate, 0, ...ofModules);
}
