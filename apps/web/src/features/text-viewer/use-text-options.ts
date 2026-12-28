import type { FormValuesDto, TextOptionDto, TextOptionsDto } from "@fdash-app/contracts";
import { pageSettings } from "@fdash-app/web-core";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback, useRef, useState } from "react";
import { useCoreClient } from "../core-client-context.tsx";
import { pagePluginSettings } from "../plugins/page-plugin-settings.ts";
import { pluginSettingsQuery } from "../plugins/plugin-settings-query.ts";
import { useDeviceKind } from "../settings/device-kind-context.tsx";

const optionsOf = (values: FormValuesDto | undefined): TextOptionsDto => ({
  wordWrap: values?.wordWrap !== false,
  lineNumbers: values?.lineNumbers === true,
});

export interface TextOptions {
  /** `undefined` until they were read. */
  readonly options: TextOptionsDto | undefined;
  /** The saved ones, once they were read. */
  readonly read: () => Promise<TextOptionsDto>;
  /** Switches one, at once and in the settings of the plugin, and answers whether that was saved. */
  readonly toggle: (option: TextOptionDto) => Promise<boolean>;
}

/** How texts are shown: settings of the plugin that brings their viewer. */
export function useTextOptions(pluginId: string): TextOptions {
  const client = useCoreClient();
  const queryClient = useQueryClient();
  const device = useDeviceKind();
  // Live events keep them current: the next text does not ask again.
  const saved = useQuery({ ...pluginSettingsQuery(client, pluginId), staleTime: 60_000 });
  const [changed, setChanged] = useState<Partial<TextOptionsDto>>({});
  const known = saved.data === undefined ? undefined : pageSettings(saved.data, device);
  const options = { ...optionsOf(known), ...changed };
  const latest = useRef({ options, device });
  latest.current = { options, device };
  const toggle = useCallback(
    async (option: TextOptionDto) => {
      const isOn = !latest.current.options[option];
      setChanged((before) => ({ ...before, [option]: isOn }));
      const settings = pagePluginSettings({
        client,
        queryClient,
        pluginId,
        device: () => latest.current.device,
      });
      const answer = await settings.saveSettings({ [option]: isOn });
      setChanged(({ [option]: _, ...others }) => others);
      return answer.ok;
    },
    [client, queryClient, pluginId],
  );
  const read = useCallback(async () => {
    // What cannot be read is as the plugin has it.
    const values = await queryClient
      .ensureQueryData(pluginSettingsQuery(client, pluginId))
      .catch(() => undefined);
    return optionsOf(values === undefined ? undefined : pageSettings(values, latest.current.device));
  }, [client, queryClient, pluginId]);
  return { options: saved.isPending ? undefined : options, read, toggle };
}
