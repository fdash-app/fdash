import type { APIRequestContext } from "@playwright/test";

/** Stores what a task of a plugin would store for the user (`ctx.kv`). */
export async function storePluginData(
  request: APIRequestContext,
  pluginId: string,
  data: Readonly<Record<string, string>>,
): Promise<void> {
  for (const [key, value] of Object.entries(data)) {
    const response = await request.put(`/api/v1/plugins/${pluginId}/kv`, {
      headers: { "x-fdash": "1" },
      data: { key, value },
    });
    if (!response.ok()) throw new Error(`Plugin data not stored: ${response.status()}`);
  }
}
