/** Waiting until a picture can be shown. */

/** The parts of an image element this needs. */
export type Decodable = Pick<HTMLImageElement, "decode" | "complete" | "naturalWidth" | "naturalHeight"> & {
  addEventListener(
    type: "load" | "error",
    listener: () => void,
    options: { readonly once: true; readonly signal: AbortSignal },
  ): void;
};

/** How long a picture that has loaded may take to decode before it is shown as it is. */
const DECODE_WAIT_MS = 2_000;

const decodeWait = () => new Promise<void>((resolve) => setTimeout(resolve, DECODE_WAIT_MS));

/**
 * Resolves once `image` is decoded, so that showing it does not flicker, and rejects when it cannot be shown. `decode()` alone
 * does not tell: WebKitGTK 2.54 never answers for a GIF that is cut off in its first picture, and rejects one whose first
 * picture is damaged, also when the next ones are right. So a picture that has loaded with a size is one all the same, at the
 * latest `wait` after it loaded; one without a width or a height (a broken file, an SVG of the size 0) shows nothing and is
 * refused.
 */
export async function decoded(image: Decodable, wait: () => Promise<void> = decodeWait): Promise<void> {
  const listening = new AbortController();
  const once = { once: true, signal: listening.signal } as const;
  const hasSize = () => image.naturalWidth > 0 && image.naturalHeight > 0;
  const failed = new Promise<never>((_, reject) => {
    image.addEventListener("error", () => reject(new Error("The picture did not load.")), once);
  });
  const loaded = new Promise<void>((resolve) => {
    if (image.complete && hasSize()) resolve();
    else image.addEventListener("load", () => resolve(), once);
  });
  const decoding = image.decode().catch((error: unknown) => {
    if (!image.complete || !hasSize()) throw error;
  });
  try {
    await Promise.race([decoding, failed, loaded.then(wait)]);
  } finally {
    listening.abort();
  }
  if (!hasSize()) throw new Error("The picture has no size.");
}
