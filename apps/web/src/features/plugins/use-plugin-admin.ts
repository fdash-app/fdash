import type { PluginDto, StagedPluginDto } from "@fdash-app/contracts";
import {
  type ClientResult,
  type CoreClientError,
  errorReason,
  InstallAnswers,
  type InstallFound,
  type UploadFile,
} from "@fdash-app/web-core";
import { useQueryClient } from "@tanstack/react-query";
import type { TFunction } from "i18next";
import { useCallback, useState } from "react";
import { useCoreClient } from "../core-client-context.tsx";
import { errorText } from "../errors/error-text.ts";
import type { PostMessage } from "../shell/use-status-messages.ts";
import { restartQueryKey } from "../system/known-restart.ts";
import { pluginsQueryKey } from "./plugin-keys.ts";
import { usePluginList } from "./use-plugin-list.ts";

const NO_PLUGINS: readonly PluginDto[] = [];
/** The core said that it installs the package. */
const CONFIRMED: InstallFound = { place: "waiting", isOwn: true };

/**
 * The plugins page's data and actions (brief 8.4, 11.11): the list, enabling and disabling at
 * once, and installs, upgrades and removals staged for the next restart. Installing is two steps:
 * the chosen package is uploaded and checked (`staged` then holds what it asks for), and only the
 * owner's confirmation stages it. A second package waits until the first is decided, so the one on the screen never
 * changes under the pointer. A failure is shown on the page (`error`), that of a confirmation with its question, which
 * then stays: the core keeps the package until it expires. The list may tell then that the package was installed all the
 * same, or that its version is there and nobody knows from which package (`InstallAnswers`).
 */
export function usePluginAdmin(t: TFunction, notify: PostMessage) {
  const client = useCoreClient();
  const queryClient = useQueryClient();
  const query = usePluginList();
  const [waiting, setWaiting] = useState<readonly StagedPluginDto[]>([]);
  const [answers] = useState(() => new InstallAnswers());
  const ask = useCallback(
    (checked: StagedPluginDto) => {
      answers.asked(checked, queryClient.getQueryData<readonly PluginDto[]>(pluginsQueryKey));
      setWaiting((others) => [...others, checked]);
    },
    [queryClient, answers],
  );
  const decided = (token: string) => setWaiting((all) => all.filter((one) => one.token !== token));
  const [uploading, setUploading] = useState(false);
  const [installing, setInstalling] = useState<string | null>(null);
  /** The last failure, with the token of the package it is about. */
  const [failure, setFailure] = useState<{ readonly text: string; readonly token?: string } | null>(null);
  const staged = waiting[0] ?? null;
  const isOfStaged = staged !== null && failure?.token === staged.token;

  const failed = useCallback(
    (cause: CoreClientError, token?: string) =>
      setFailure({
        text: t("plugins.adminFailed", { message: errorText(t, cause) }),
        ...(token === undefined ? {} : { token }),
      }),
    [t],
  );
  /** The list and the restart state follow a change (the event also reloads them). */
  const reload = useCallback(
    () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: pluginsQueryKey }),
        queryClient.invalidateQueries({ queryKey: restartQueryKey }),
      ]),
    [queryClient],
  );
  /** Runs a change that is made or fails. */
  const change = useCallback(
    async <T>(call: Promise<ClientResult<T>>, done?: () => void) => {
      setFailure(null);
      const result = await call;
      if (!result.ok) return failed(result.error);
      done?.();
      await reload();
    },
    [reload, failed],
  );

  /** Asks the core itself, and once: a query would wait for the connection to come back. */
  const find = async (
    confirmed: StagedPluginDto,
    cause: CoreClientError,
  ): Promise<InstallFound | undefined> => {
    const read = await client.listPlugins();
    if (!read.ok) return undefined;
    const { plugins } = read.value;
    queryClient.setQueryData(pluginsQueryKey, plugins);
    return answers.found(confirmed, cause, plugins);
  };

  return {
    plugins: query.data ?? NO_PLUGINS,
    loading: query.isPending,
    error: isOfStaged ? null : (failure?.text ?? null),
    staged,
    /** What went wrong when the package that is asked about was confirmed. */
    stagedError: isOfStaged ? failure.text : null,
    /** Whether the package that is asked about is being installed. */
    installing: staged !== null && installing === staged.token,
    uploading,
    enable: (id: string) => void change(client.enablePlugin({ params: { id } })),
    disable: (id: string) => void change(client.disablePlugin({ params: { id } })),
    /** Lets a plugin that asks for it change files without the preview, or takes that back. */
    setChanges: (id: string, changes: "preview" | "direct") =>
      void change(client.setPluginChanges({ params: { id }, body: { changes } })),
    remove: (plugin: PluginDto, deleteData: boolean) =>
      void change(
        client.removePlugin({
          params: { id: plugin.id },
          query: { deleteData: deleteData ? "true" : "false" },
        }),
        () => notify(t("plugins.removal.staged", { name: plugin.name })),
      ),
    cancelChange: (id: string) => void change(client.cancelPluginChange({ params: { id } })),
    /** Uploads the chosen package; `staged` then asks for the confirmation. */
    upload: async (file: UploadFile) => {
      setFailure(null);
      setUploading(true);
      const result = await client.installPlugin(file);
      setUploading(false);
      if (result.ok) ask(result.value);
      else failed(result.error);
    },
    /** Asks to confirm a package that was staged in another way than `upload` (a module downloaded it). */
    ask,
    /** Installs this package, the one the owner was shown; `keepData` keeps the data of the same plugin from another source. */
    confirm: async (confirmed: StagedPluginDto, keepData: boolean) => {
      const { token, plugin } = confirmed;
      const { name, version } = plugin;
      setInstalling(token);
      setFailure(null);
      answers.sent(confirmed);
      const query = keepData ? { query: { keepData: "true" as const } } : {};
      const result = await client.confirmPluginInstall({ params: { token }, ...query });
      const found = result.ok ? CONFIRMED : await find(confirmed, result.error);
      answers.answered(confirmed);
      if (found?.isOwn === true) {
        decided(token);
        notify(t(`plugins.install.done.${found.place}`, { name }));
        await reload();
      } else if (!result.ok) {
        // The core has discarded it: another try would fail as well.
        if (errorReason(result.error) === "NOT_FOUND") decided(token);
        const reason = errorText(t, result.error);
        if (found === undefined) failed(result.error, token);
        else
          setFailure({ token, text: t(`plugins.install.unsure.${found.place}`, { reason, name, version }) });
      }
      setInstalling((current) => (current === token ? null : current));
    },
    /**
     * Drops the package unconfirmed (the core discards it when it expires), or only its question when the core has not
     * answered for long: the list then tells what became of it.
     */
    dismiss: (refused: StagedPluginDto) => {
      decided(refused.token);
      if (installing === refused.token) void queryClient.invalidateQueries({ queryKey: pluginsQueryKey });
    },
  };
}
