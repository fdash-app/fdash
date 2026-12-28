import type { PluginDto, StagedPluginDto } from "@fdash-app/contracts";
import {
  type ClientResult,
  type CoreClientError,
  errorReason,
  isInstallPending,
  type UploadFile,
} from "@fdash-app/web-core";
import { useQueryClient } from "@tanstack/react-query";
import type { TFunction } from "i18next";
import { useCallback, useRef, useState } from "react";
import { useCoreClient } from "../core-client-context.tsx";
import { errorText } from "../errors/error-text.ts";
import type { PostMessage } from "../shell/use-status-messages.ts";
import { restartQueryKey } from "../system/known-restart.ts";
import { pluginsQueryKey } from "./plugin-keys.ts";
import { usePluginList } from "./use-plugin-list.ts";

const NO_PLUGINS: readonly PluginDto[] = [];
const versionOf = ({ plugin }: StagedPluginDto) => `${plugin.id} ${plugin.version}`;

/**
 * The plugins page's data and actions (brief 8.4, 11.11): the list, enabling and disabling at
 * once, and installs, upgrades and removals staged for the next restart. Installing is two steps:
 * the chosen package is uploaded and checked (`staged` then holds what it asks for), and only the
 * owner's confirmation stages it. A second package waits until the first is decided, so the one on the screen never
 * changes under the pointer. A failure is shown on the page (`error`), that of a confirmation with its question, which
 * then stays: the core keeps the package until it expires. Where only the answer was lost, the list tells that the
 * plugin waits for the restart, and it counts as installed.
 */
export function usePluginAdmin(t: TFunction, notify: PostMessage) {
  const client = useCoreClient();
  const queryClient = useQueryClient();
  const query = usePluginList();
  const [waiting, setWaiting] = useState<readonly StagedPluginDto[]>([]);
  /**
   * The packages of which the same version may have waited for the restart already when they were asked about, by token,
   * and those installed here, by `versionOf`: that such a version waits does not tell that this package was installed.
   */
  const waitedBefore = useRef(new Set<string>());
  const ask = useCallback(
    (checked: StagedPluginDto) => {
      const known = queryClient.getQueryData<readonly PluginDto[]>(pluginsQueryKey);
      if (known === undefined || isInstallPending(known, checked)) waitedBefore.current.add(checked.token);
      setWaiting((others) => [...others, checked]);
    },
    [queryClient],
  );
  const decided = (token: string) => setWaiting((all) => all.filter((one) => one.token !== token));
  const [uploading, setUploading] = useState(false);
  const [installing, setInstalling] = useState<string | null>(null);
  /** The last failure, with the token of the package that was not installed. */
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
  /** Runs a change; the list and the restart state follow (the event also reloads them). */
  const change = useCallback(
    async <T>(
      call: Promise<ClientResult<T>>,
      done?: () => void,
      /** Whether a failed change was made all the same. */
      isMade: (cause: CoreClientError) => Promise<boolean> = async (cause) => {
        failed(cause);
        return false;
      },
    ) => {
      setFailure(null);
      const result = await call;
      if (!result.ok && !(await isMade(result.error))) return;
      done?.();
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: pluginsQueryKey }),
        queryClient.invalidateQueries({ queryKey: restartQueryKey }),
      ]);
    },
    [queryClient, failed],
  );

  /** Asks the core itself, and once: a query would wait for the connection to come back. */
  const isInstalledAnyway = async (confirmed: StagedPluginDto): Promise<boolean> => {
    const read = await client.listPlugins();
    if (!read.ok) return false;
    const { plugins } = read.value;
    queryClient.setQueryData(pluginsQueryKey, plugins);
    const before = waitedBefore.current;
    if (before.has(confirmed.token) || before.has(versionOf(confirmed))) return false;
    return isInstallPending(plugins, confirmed);
  };

  return {
    plugins: query.data ?? NO_PLUGINS,
    loading: query.isPending,
    error: isOfStaged ? null : (failure?.text ?? null),
    staged,
    /** Why the package that is asked about was not installed when it was confirmed. */
    stagedError: isOfStaged ? failure.text : null,
    /** Whether the package that is asked about is being installed. */
    installing: staged !== null && installing === staged.token,
    uploading,
    enable: (id: string) => void change(client.enablePlugin({ params: { id } })),
    disable: (id: string) => void change(client.disablePlugin({ params: { id } })),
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
      const { token } = confirmed;
      setInstalling(token);
      const query = keepData ? { query: { keepData: "true" as const } } : {};
      await change(
        client.confirmPluginInstall({ params: { token }, ...query }),
        () => {
          waitedBefore.current.add(versionOf(confirmed));
          decided(token);
          notify(t("plugins.install.staged", { name: confirmed.plugin.name }));
        },
        async (cause) => {
          if (await isInstalledAnyway(confirmed)) return true;
          // The core has discarded it: another try would fail as well.
          if (errorReason(cause) === "NOT_FOUND") decided(token);
          failed(cause, token);
          return false;
        },
      );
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
