/** The address the original of a picture is drawn from. */

const SVG_TYPE = "image/svg+xml";

/** What it needs of the browser. */
export interface UrlTools {
  readonly fetch: (url: string) => Promise<Pick<Response, "ok" | "status" | "arrayBuffer">>;
  readonly createObjectUrl: (blob: Blob) => string;
  readonly revokeObjectUrl: (url: string) => void;
}

const browserTools: UrlTools = {
  fetch: (url) => fetch(url, { credentials: "omit" }),
  createObjectUrl: (blob) => URL.createObjectURL(blob),
  revokeObjectUrl: (url) => URL.revokeObjectURL(url),
};

/**
 * Runs `draw` with an address the browser draws. fdash sends an SVG file as plain bytes, as it may hold scripts (brief 12), and
 * no browser takes those for a picture; so it is read here and named an SVG for the `<img>` alone, which runs no scripts.
 */
export async function withOriginalUrl<T>(
  name: string,
  url: string,
  draw: (src: string) => Promise<T>,
  tools: UrlTools = browserTools,
): Promise<T> {
  if (!name.toLowerCase().endsWith(".svg")) return draw(url);
  const response = await tools.fetch(url);
  if (!response.ok) throw new Error(`The image answered ${String(response.status)}`);
  const src = tools.createObjectUrl(new Blob([await response.arrayBuffer()], { type: SVG_TYPE }));
  try {
    return await draw(src);
  } finally {
    // What is drawn stays drawn.
    tools.revokeObjectUrl(src);
  }
}
