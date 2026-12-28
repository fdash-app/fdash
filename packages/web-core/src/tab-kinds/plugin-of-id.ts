/**
 * The plugin a viewer or a page belongs to, by its id (`text-viewer.text`): the manifest makes it begin with the id of
 * the plugin, which has no dot. So a tab knows its plugin also while the plugin is off or not known yet.
 */
export function pluginOfId(id: string): string {
  const [pluginId = id] = id.split(".", 1);
  return pluginId;
}
