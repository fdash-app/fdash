/** Opens a page of the web outside of fdash, as a link to it does (ui-kit `ExternalLink`), and tells it nothing about fdash. */
export function openExternalPage(url: string): void {
  window.open(url, "_blank", "noopener,noreferrer");
}
