import type { TFunction } from "i18next";
import { useCallback, useMemo } from "react";
import type { ClipboardEvents } from "../clipboard/clipboard-events.ts";
import { errorText } from "../errors/error-text.ts";
import type { FileActionEvents } from "../files/use-file-actions.ts";
import { jobName } from "../jobs/job-label-text.ts";
import { usePathStyle } from "../paths/path-style-context.tsx";
import { saveAndSay } from "../settings/save-and-say.ts";
import type { SaveSettings } from "../settings/use-settings.ts";
import type { WorkspaceStore } from "../workspace/workspace-store.ts";
import { useStatusMessages } from "./use-status-messages.ts";

/**
 * The status line's messages (owner decision 2026-12-21, they left the header): what file actions,
 * uploads, the clipboard, settings and user data report, each turned into one translated line
 * here, an error when something failed (it stays until the user acts on it).
 */
export function useShellNotices(options: {
  readonly t: TFunction;
  /** The workspace: a finished transfer or delete clears the selection it acted on. */
  readonly store: WorkspaceStore;
  readonly save: SaveSettings;
  readonly now: () => number;
  /** A size in the user's format (the upload limit). */
  readonly size: (bytes: number) => string;
}) {
  const { t, store, save, size } = options;
  const clearSelection = useCallback(
    () => store.dispatch({ type: "select", names: [], mode: "replace" }),
    [store],
  );
  const paths = usePathStyle();
  const status = useStatusMessages(options.now);
  const setNotice = status.post;

  const fileEvents = useMemo(
    (): FileActionEvents => ({
      onStarted: (label) => setNotice(t("jobs.started", { label: jobName(t, paths, label) })),
      // An upload is a job (ADR-0029): its start and its end are said like any job's.
      onUnreadable: (paths) =>
        setNotice(t("upload.unreadable", { count: paths.length, name: paths[0] ?? "" }), "error"),
      onUploadFailed: (error) => setNotice(t("upload.failed", { message: errorText(t, error) }), "error"),
      onUploadTooLarge: (name, maxBytes) =>
        setNotice(
          name === undefined
            ? t("upload.tooLargeAny", { limit: size(maxBytes) })
            : t("upload.tooLarge", { name, limit: size(maxBytes) }),
          "error",
        ),
      onUploadBusy: () => setNotice(t("upload.busy")),
      onSubmitted: (action) => {
        if (action.kind === "transfer" || action.kind === "delete") clearSelection();
      },
      onAbandoned: () => setNotice(t("fileActions.abandoned")),
      onFailed: (error) => setNotice(t("drag.failed", { message: errorText(t, error) }), "error"),
    }),
    [t, paths, clearSelection, setNotice, size],
  );

  const clipboardEvents: ClipboardEvents = {
    onStored: (mode, count, onlyHere = 0) => {
      clearSelection();
      const stored = t(mode === "copy" ? "clipboard.copied" : "clipboard.cut", { count });
      setNotice(onlyHere === 0 ? stored : `${stored} ${t("clipboard.onlyHere", { count: onlyHere })}`);
    },
    onUnavailable: (problem) => setNotice(t(`clipboard.problem.${problem}`), "error"),
    onNothingToPaste: (reason) => setNotice(t(`clipboard.nothing.${reason}`)),
    onNotItems: (counts) => {
      const kinds = (["outside", "gone", "denied", "unsupported", "failed"] as const)
        .filter((kind) => counts[kind] > 0)
        .map((kind) => t(`clipboard.notItems.${kind}`, { count: counts[kind] }));
      setNotice(t("clipboard.nothingPasted", { problems: kinds.join(", ") }), "error");
    },
    onPasted: (label) => setNotice(t("jobs.started", { label: jobName(t, paths, label) })),
    onFailed: (error) => setNotice(t("clipboard.failed", { message: errorText(t, error) }), "error"),
  };

  return {
    status,
    setNotice,
    fileEvents,
    clipboardEvents,
    saveSettingsChange: saveAndSay(t, save, setNotice),
  };
}
