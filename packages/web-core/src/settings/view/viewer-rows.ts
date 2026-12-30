import type { PluginDto } from "@fdash-app/contracts";
import type { InputMode } from "../../layout/layout-policy.ts";
import { fileTypeTable } from "../../plugins/file-types.ts";
import { CHOICES_SETTING, type OpenerKind, viewersFor } from "../../plugins/viewers.ts";
import type { SettingsTarget } from "../settings-sets.ts";
import type { StoredUserSettings } from "../stored-user-settings.ts";
import type { AppSettingRow, SettingChoice } from "./setting-row.ts";

/** The value of an extension without a chosen viewer: fdash decides. */
const NONE = "";

export interface ViewerRowsQuery {
  readonly plugins: readonly PluginDto[];
  readonly input: InputMode;
  readonly stored: StoredUserSettings;
  readonly target: SettingsTarget;
}

/**
 * The viewers and editors the user chose for good ("Always use for .log"), one row per extension that has one Everywhere
 * or for the phone; an extension with both has two. For the phone "no choice" is offered only where Everywhere has none
 * either: a set cannot say it.
 */
export function viewerRows(query: ViewerRowsQuery): readonly AppSettingRow[] {
  return [...choiceRows("viewers", query), ...choiceRows("editors", query)];
}

function choiceRows(
  of: OpenerKind,
  { plugins, input, stored, target }: ViewerRowsQuery,
): readonly AppSettingRow[] {
  const map = CHOICES_SETTING[of];
  const everywhere = stored.settings[map];
  const phone = stored.sets.phone[map];
  const extensions = Object.keys({ ...everywhere, ...phone }).sort();
  const fileTypes = fileTypeTable(plugins);
  return extensions.map((extension): AppSettingRow => {
    const name = `file${extension}`;
    const { viewers } = viewersFor(plugins, { of, name, input, fileTypes, choices: {} });
    const offered = viewers.map(({ id, title }): SettingChoice => ({ value: id, text: { words: title } }));
    // One whose plugin is gone or off keeps its place, by its id.
    const chosen = [everywhere[extension], phone?.[extension]];
    const gone = [...new Set(chosen)].filter(
      (id): id is string => id !== undefined && !viewers.some((viewer) => viewer.id === id),
    );
    const canBeNone = target === "everywhere" || everywhere[extension] === undefined;
    return {
      id: `${of === "viewers" ? "viewer" : "editor"}.${extension}`,
      label: of === "viewers" ? { words: extension } : { key: "fileTypes.editorOf", values: { extension } },
      control: {
        kind: "choice",
        options: [
          ...(canBeNone ? [{ value: NONE, text: { key: "fileTypes.automatic" } }] : []),
          ...offered,
          ...gone.map((id) => ({ value: id, text: { words: id } })),
        ],
      },
      read: (values) => values[map][extension] ?? NONE,
      change: (_, value) =>
        typeof value === "string" ? { [map]: { [extension]: value === NONE ? null : value } } : null,
      back: () => ({ [map]: { [extension]: null } }),
      isIn: (set) => set[map]?.[extension] !== undefined,
      applies: () => true,
    };
  });
}
