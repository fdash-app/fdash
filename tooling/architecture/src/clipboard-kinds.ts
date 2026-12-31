/**
 * Which clipboard the web client has is chosen in one place (docs/progress/system-menu-plan.md): code
 * outside the clipboard's folders asks `ClipboardActions` and never which implementation it is, so
 * none of an implementation's names appear there, nor the calls that only it makes.
 */

const SCANNED = /^(?:packages\/web-core|apps\/web)\/src\//;
/** The clipboard's folders; the one that chooses is in the app's. */
const OWN = /^(?:packages\/web-core\/src\/clipboard|apps\/web\/src\/features\/clipboard)\//;
const NAMES = /\b(?:draftClipboard|DraftCalls|createDraft|pasteDraft)\b/;

export function clipboardKindViolations(file: string, source: string): readonly string[] {
  if (!SCANNED.test(file) || OWN.test(file) || /\.test\.tsx?$/.test(file)) return [];
  return source
    .split("\n")
    .flatMap((line, index) => (NAMES.test(line) ? [`${file}:${index + 1}: ${line.trim()}`] : []));
}
