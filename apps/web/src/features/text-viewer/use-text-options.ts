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
  /** Switches one, at once and in the settings of the plugin, and answers whether that was saved. */
  readonly toggle: (option: TextOptionDto) => Promise<boolean>;
}

/** How texts are shown: settings of the plugin that brings their viewer. */
export function useTextOptions(pluginId: string): TextOptions {
  const client = useCoreClient();
  const queryClient = useQueryClient();
  const device = useDeviceKind();
  const saved = useQuery(pluginSettingsQuery(client, pluginId));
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
  return { options: saved.isPending ? undefined : options, toggle };
}
