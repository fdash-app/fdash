import type { PluginDto } from "@fdash-app/contracts";
import {
  fileTypeTable,
  hasContentRules,
  type InputMode,
  type ViewedFile,
  type ViewerMatches,
  viewersFor,
} from "@fdash-app/web-core";
import { useCallback, useMemo } from "react";
import { useContentTypes } from "../plugins/use-content-types.ts";
import { useSettings } from "../settings/use-settings.ts";

/** Which viewers open a file (web-core `viewersFor`, with the user's "Always use" choices), by its name or by its content. */
export function useViewerMatches(plugins: readonly PluginDto[], input: InputMode) {
  const choices = useSettings().data?.settings.defaultViewers;
  const fileTypes = useMemo(() => fileTypeTable(plugins), [plugins]);
  const contentTypes = useContentTypes();
  const matchesOf = useCallback(
    (name: string, contentType: string | null | undefined): ViewerMatches =>
      viewersFor(plugins, {
        name,
        input,
        fileTypes,
        choices: choices ?? {},
        ...(contentType == null ? {} : { contentType }),
      }),
    [plugins, input, fileTypes, choices],
  );
  /** The file's viewers by its content's type, asked of the probe when not known yet. */
  const probedMatches = useCallback(
    async (file: ViewedFile) =>
      matchesOf(file.name, hasContentRules(fileTypes) ? await contentTypes.probe(file, "open") : undefined),
    [matchesOf, contentTypes, fileTypes],
  );
  return { matchesOf, probedMatches, contentTypes, fileTypes };
}
