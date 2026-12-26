import type { FileAccess } from "@fdash-app/plugin-sdk/web";

/** The address the original of a picture is drawn from. */

const SVG_TYPE = "image/svg+xml";

/**
 * The largest SVG file that is drawn. While it is read as a drawing, the browser's tab answers nothing, and Firefox takes far
 * longer for one long text in it (a picture inside): 5 MB took 5 s, 10 MB more than 12 s.
 */
export const MAX_SVG_BYTES = 5 * 1024 * 1024;

/** The SVG file is larger than {@link MAX_SVG_BYTES}. */
export class SvgTooLarge extends Error {}

/** What it needs of the browser. */
export interface UrlTools {
  readonly fetch: (
    url: string,
    signal: AbortSignal,
  ) => Promise<Pick<Response, "ok" | "status" | "headers" | "body" | "arrayBuffer">>;
  readonly createObjectUrl: (blob: Blob) => string;
  readonly revokeObjectUrl: (url: string) => void;
}

const browserTools: UrlTools = {
  fetch: (url, signal) => fetch(url, { credentials: "omit", signal }),
  createObjectUrl: (blob) => URL.createObjectURL(blob),
  revokeObjectUrl: (url) => URL.revokeObjectURL(url),
};

/**
 * Runs `draw` with an address the browser draws. fdash sends an SVG file as plain bytes, as it may hold scripts (brief 12), and
 * no browser takes those for a picture; so it is read here, once and until `signal` aborts, and named an SVG for the `<img>`
 * alone, which runs no scripts. Other pictures the element reads itself: it cannot see the answer's status, so a failure asks
 * fdash for a new URL, once.
 */
export async function withOriginalUrl<T>(
  file: {
    readonly name: string;
    readonly access: Pick<FileAccess, "fetch" | "load">;
    readonly signal: AbortSignal;
  },
  draw: (src: string) => Promise<T>,
  tools: UrlTools = browserTools,
): Promise<T> {
  if (!file.name.toLowerCase().endsWith(".svg")) return file.access.load(draw);
  const src = tools.createObjectUrl(new Blob([await svgBytes(file, tools)], { type: SVG_TYPE }));
  try {
    return await draw(src);
  } finally {
    // What is drawn stays drawn.
    tools.revokeObjectUrl(src);
  }
}

async function svgBytes(
  file: { readonly access: Pick<FileAccess, "fetch">; readonly signal: AbortSignal },
  tools: UrlTools,
): Promise<ArrayBuffer> {
  const response = await file.access.fetch((url) => tools.fetch(url, file.signal));
  if (!response.ok) throw new Error(`The image answered ${String(response.status)}`);
  if (Number(response.headers.get("content-length")) > MAX_SVG_BYTES) {
    await response.body?.cancel().catch(() => undefined);
    throw new SvgTooLarge();
  }
  const bytes = await response.arrayBuffer();
  // A proxy may leave the length out.
  if (bytes.byteLength > MAX_SVG_BYTES) throw new SvgTooLarge();
  return bytes;
}
