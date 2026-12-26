/** Waiting until a picture can be shown. */

/** The parts of an image element this needs. */
export type Decodable = Pick<HTMLImageElement, "decode" | "complete" | "naturalWidth">;

/**
 * Resolves once `image` is decoded, so that showing it does not flicker, and rejects when it cannot be shown. WebKit rejects
 * some pictures it shows (GIF and SVG in WebKitGTK 2.54): one that has loaded with a size is a picture all the same, while a
 * broken file has none.
 */
export async function decoded(image: Decodable): Promise<void> {
  try {
    await image.decode();
  } catch (error) {
    if (!image.complete || image.naturalWidth === 0) throw error;
  }
}
