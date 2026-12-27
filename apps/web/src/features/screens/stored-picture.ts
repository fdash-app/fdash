/**
 * Pictures made of pixels. Never SVG: an `<img>` runs no scripts of it, but a drawing of 1 KB can keep the browser at work for
 * minutes, and fdash answers nothing meanwhile.
 */
const PIXEL_TYPES: ReadonlySet<string> = new Set([
  "image/avif",
  "image/bmp",
  "image/gif",
  "image/jpeg",
  "image/jpg",
  "image/png",
  "image/vnd.microsoft.icon",
  "image/webp",
  "image/x-icon",
]);

/**
 * The URL of a picture that a plugin stored, or `null` when fdash does not draw it: another type, or an address of the web, as
 * fdash asks nobody for a picture because a plugin says so.
 */
export function storedPictureUrl(value: unknown): string | null {
  if (typeof value !== "string") return null;
  const type = /^data:([^;,]*)[^,]*,/i.exec(value)?.[1];
  return type !== undefined && PIXEL_TYPES.has(type.trim().toLowerCase()) ? value : null;
}
