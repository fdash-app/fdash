import type { FormValuesDto, VfsPathDto, ViewState } from "@fdash-app/contracts";
import { type DeviceKind, pageSettings, type ViewerData } from "@fdash-app/web-core";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { TextLogic } from "../../infrastructure/text-logic/text-logic.ts";
import type { TextOption } from "../../infrastructure/text-logic/text-view.ts";
import { useCoreClient } from "../core-client-context.tsx";
import { pagePluginSettings } from "../plugins/page-plugin-settings.ts";
import { pluginSettingsQuery } from "../plugins/plugin-settings-query.ts";
import { useDeviceKind } from "../settings/device-kind-context.tsx";
import { type OpenText, openText } from "./open-texts.ts";

const PLUGIN = "text-viewer";
/** The place is kept once the text stands still. */
const KEEP_MS = 500;

type Options = Readonly<Record<TextOption, boolean>>;

function optionsOf(values: FormValuesDto | undefined): Options {
  return { wordWrap: values?.wordWrap !== false, lineNumbers: values?.lineNumbers === true };
}

const byteOf = (state: ViewState | null): number => {
  const byte = typeof state === "object" && state !== null && !Array.isArray(state) ? state.byte : undefined;
  return typeof byte === "number" && Number.isSafeInteger(byte) && byte > 0 ? byte : 0;
};

/** The text of a viewer's tab, drawn with the font of `place`; `undefined` until it is there. */
export function useOpenText(
  tabId: string,
  data: ViewerData,
  place: HTMLElement | null,
  keepPlace: (path: VfsPathDto, state: ViewState) => void,
): { readonly text: OpenText | undefined; readonly options: Options; readonly error: string | undefined } {
  const client = useCoreClient();
  const queryClient = useQueryClient();
  const device = useDeviceKind();
  const saved = useQuery(pluginSettingsQuery(client, PLUGIN));
  const [changed, setChanged] = useState<Partial<Options>>({});
  const [text, setText] = useState<OpenText>();
  const [error, setError] = useState<string>();
  const known = saved.data === undefined ? undefined : pageSettings(saved.data, device);
  const { wordWrap, lineNumbers } = { ...optionsOf(known), ...changed };
  const latest = useRef({ options: { wordWrap, lineNumbers }, device, data, keepPlace });
  latest.current = { options: { wordWrap, lineNumbers }, device, data, keepPlace };
  useEffect(() => TextLogic.prepare(), []);

  const key = JSON.stringify([data.viewerId, data.path]);
  const isReady = place !== null && !saved.isPending;
  useEffect(() => {
    if (!isReady) return undefined;
    const { path, state } = latest.current.data;
    let [byte, isKept, isGone] = [byteOf(state), true, false];
    let later: ReturnType<typeof setTimeout> | undefined;
    const keep = () => {
      clearTimeout(later);
      if (isKept) return;
      isKept = true;
      latest.current.keepPlace(path, { byte });
    };
    const toggle = async (option: TextOption) => {
      const isOn = !latest.current.options[option];
      setChanged((before) => ({ ...before, [option]: isOn }));
      const settings = pagePluginSettings({
        client,
        queryClient,
        pluginId: PLUGIN,
        device: (): DeviceKind => latest.current.device,
      });
      const answer = await settings.saveSettings({ [option]: isOn });
      setChanged(({ [option]: _, ...others }) => others);
      if (!answer.ok) opened?.session.act((logic) => logic.tell(`Not saved: ${answer.error.message}`));
    };
    const onPlace = (now: number) => {
      if (now === byte) return;
      [byte, isKept] = [now, false];
      clearTimeout(later);
      later = setTimeout(keep, KEEP_MS);
    };
    let opened: OpenText | undefined;
    openText(tabId, key, place, {
      client,
      pluginId: PLUGIN,
      path,
      byte,
      options: latest.current.options,
      onToggle: (option) => void toggle(option),
      onPlace,
    }).then(
      (open) => {
        opened = open;
        if (isGone) open.session.rest();
        else setText(open);
      },
      (reason: unknown) => setError(reason instanceof Error ? reason.message : String(reason)),
    );
    addEventListener("pagehide", keep);
    return () => {
      isGone = true;
      removeEventListener("pagehide", keep);
      keep();
      opened?.session.rest();
      setText(undefined);
    };
  }, [tabId, key, isReady, place, client, queryClient]);

  useEffect(() => {
    text?.session.act((logic) => logic.setOptions({ wordWrap, lineNumbers }));
  }, [text, wordWrap, lineNumbers]);
  return { text, options: { wordWrap, lineNumbers }, error };
}
