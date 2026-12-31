/** The longest path every program of Windows takes without the long form. */
const SHORT_PATH_LIMIT = 260;

/** A path of Windows as other programs take it: without `\\?\` wherever the short form holds it. */
export function plainOsPath(path: string): string {
  let plain = path;
  if (path.startsWith("\\\\?\\UNC\\")) plain = `\\\\${path.slice(8)}`;
  else if (/^\\\\\?\\[A-Za-z]:\\/.test(path)) plain = path.slice(4);
  return plain.length < SHORT_PATH_LIMIT ? plain : path;
}
