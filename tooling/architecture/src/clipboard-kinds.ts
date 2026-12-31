/**
 * Which clipboard the web client has is chosen in one place (docs/progress/system-menu-plan.md): code
 * outside the clipboard's folders asks `ClipboardActions` and never which implementation it is, so
 * none of an implementation's names appear there, nor the calls that only it makes. The platform and the desktop
 * app's part of it only offer the computer's clipboard; they do not choose.
 */

const SCANNED = /^(?:packages\/web-core|apps\/web)\/src\//;
/** The clipboard's folders; the one that chooses is in the app's. */
const OWN = /^(?:packages\/web-core\/src\/clipboard|apps\/web\/src\/features\/clipboard)\//;
/** Where the capability is declared and provided. */
const CAPABILITY =
  /^(?:packages\/web-core\/src\/ports\/platform\.ts$|apps\/web\/src\/infrastructure\/desktop\/)/;
const NAMES =
  /\b(?:draftClipboard|DraftCalls|createDraft|pasteDraft|systemClipboard|SystemClipboardCalls|clipboardFiles)\b/;

export function clipboardKindViolations(file: string, source: string): readonly string[] {
  if (!SCANNED.test(file) || OWN.test(file) || CAPABILITY.test(file) || /\.test\.tsx?$/.test(file)) return [];
  return source
    .split("\n")
    .flatMap((line, index) => (NAMES.test(line) ? [`${file}:${index + 1}: ${line.trim()}`] : []));
}
