import type { CoreClient } from "../ports/core-client.ts";
import type { DeviceKind } from "../settings/device-kind.ts";
import type { Schedule } from "./outbox.ts";
import type { ScreenHost } from "./screen-host.ts";

/** What a `ScreenClient` stands on. */
export interface ScreenClientDeps {
  readonly client: Pick<
    CoreClient,
    | "openPluginScreen"
    | "sendScreenMessages"
    | "closePluginScreen"
    | "rememberOnScreen"
    | "forgetOnScreen"
    | "listRemembered"
    | "subscribe"
  >;
  readonly pluginId: string;
  readonly screenId: string;
  readonly host: ScreenHost;
  readonly schedule: Schedule;
  readonly newId: () => string;
  /** What fdash runs on now: phones have values of their own. */
  readonly device: () => DeviceKind;
}

/** Has the plugin open the screen with what is stored for it by now. */
export const openInCore = (
  { client, pluginId, screenId, host }: Pick<ScreenClientDeps, "client" | "pluginId" | "screenId" | "host">,
  session: string,
) =>
  client.openPluginScreen({
    params: { id: pluginId, screenId },
    body: { session, opening: host.opening() },
  });

/** The core forgets the session, and with it the plugin does. */
export function closeInCore(
  { client, pluginId, screenId }: Pick<ScreenClientDeps, "client" | "pluginId" | "screenId">,
  session: string,
): void {
  void client.closePluginScreen({ params: { id: pluginId, screenId }, query: { session } });
}
