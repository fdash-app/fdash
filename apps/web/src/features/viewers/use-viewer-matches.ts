import type { PluginDto } from "@fdash-app/contracts";
import {
  CHOICES_SETTING,
  fileTypeTable,
  hasContentRules,
  type InputMode,
  type OpenerKind,
  type ViewedFile,
  type ViewerMatches,
  viewersFor,
} from "@fdash-app/web-core";
import { useCallback, useMemo } from "react";
import { useContentTypes } from "../plugins/use-content-types.ts";
import { useSettings } from "../settings/use-settings.ts";

/**
 * Which viewers, or editors, open a file (web-core `viewersFor`, with the user's "Always use" choices for each), by its name
 * or by its content.
 */
export function useViewerMatches(plugins: readonly PluginDto[], input: InputMode) {
  const settings = useSettings().data?.settings;
  const fileTypes = useMemo(() => fileTypeTable(plugins), [plugins]);
  const contentTypes = useContentTypes();
  const matchesOf = useCallback(
    (name: string, contentType: string | null | undefined, of: OpenerKind = "viewers"): ViewerMatches =>
      viewersFor(plugins, {
        of,
        name,
        input,
        fileTypes,
        choices: settings?.[CHOICES_SETTING[of]] ?? {},
        ...(contentType == null ? {} : { contentType }),
      }),
    [plugins, input, fileTypes, settings],
  );
  /** The file's viewers by its content's type, asked of the probe when not known yet. */
  const probedMatches = useCallback(
    async (file: ViewedFile, of?: OpenerKind) =>
      matchesOf(
        file.name,
        hasContentRules(fileTypes) ? await contentTypes.probe(file, "open") : undefined,
        of,
      ),
    [matchesOf, contentTypes, fileTypes],
  );
  return { matchesOf, probedMatches, contentTypes, fileTypes };
}
