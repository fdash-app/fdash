/**
 * File name endings of the images the browser itself draws: those the viewer opens, so the manifest has the same list
 * (`image-names.test.ts` compares them).
 */
export const IMAGE_EXTENSIONS = [".jpg", ".jpeg", ".png", ".gif", ".webp", ".avif", ".bmp", ".svg", ".ico"];

/** Whether the browser draws a file of this name itself; other formats only through renditions. */
export function browserShows(name: string): boolean {
  const lower = name.toLowerCase();
  return IMAGE_EXTENSIONS.some((extension) => lower.length > extension.length && lower.endsWith(extension));
}
