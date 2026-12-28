import type { PluginDto, RememberedScreensDto } from "@fdash-app/contracts";
import type { APIRequestContext } from "@playwright/test";

/** Lets the screens of every plugin forget how the user likes them, on computers and on phones. */
export async function resetRememberedScreens(request: APIRequestContext): Promise<void> {
  const answer = await request.get("/api/v1/plugins");
  if (answer.status() !== 200) throw new Error(`Plugins not read: ${answer.status()}`);
  const { plugins } = (await answer.json()) as { readonly plugins: readonly PluginDto[] };
  for (const { id } of plugins.filter(({ screens = [] }) => screens.length > 0)) {
    const response = await request.delete(`/api/v1/plugins/${id}/remembered`, {
      headers: { "x-fdash": "1" },
    });
    if (!response.ok()) throw new Error(`The screens of ${id} do not forget: ${response.status()}`);
  }
}

/** On which kinds of device the screens of a plugin remember something. */
export async function rememberedOn(request: APIRequestContext, pluginId: string): Promise<string[]> {
  const answer = await request.get(`/api/v1/plugins/${pluginId}/remembered`);
  if (answer.status() !== 200) throw new Error(`Not read what ${pluginId} remembers: ${answer.status()}`);
  return ((await answer.json()) as RememberedScreensDto).items.map(({ device }) => device);
}
