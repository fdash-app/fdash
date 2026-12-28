/** Lines so low that a box which cuts its text (`truncate`) cuts the "g" too: some fonts need 1.36 of their size, `leading-snug` has 1.375. */
const LOW_LINES = /(?<=["`\s:])(leading-(?:tight|none|\[[^\]]*\]|[\d.]+))(?=["`\s]|$)/g;
/** The same with the size of the letters: `text-sm/4`, `text-sm/tight`, `text-(length:--x)/[1.2]`. A colour's `/60` is no line. */
const LOW_LINES_WITH_SIZE =
  /(?<=["`\s:])(text-(?:name|meta|field|xs|sm|base|lg|[2-9]?xl|\[[^\]]*\]|\(length:[^)]*\))\/(?:tight|none|\[[^\]]*\]|[\d.]+))(?=["`\s]|$)/g;
/** Where nothing cuts the text. */
const LOW_LINES_ALLOW_LIST: Readonly<Record<string, string>> = {
  "packages/ui-kit/src/action-bar.tsx": "labels in one line that is never cut",
  "packages/ui-kit/src/count-badges.tsx": "numbers in a circle",
  "packages/ui-kit/src/tag.tsx": "a word that is never cut",
  "apps/web/src/infrastructure/text-logic/text-lines.ts": "lines of a text, which end where they end",
  "apps/web/src/ui/settings/restart-notice.tsx": "a paragraph that wraps",
  "apps/web/src/ui/settings/settings-strip.tsx": "a paragraph that wraps",
};

/** Lines lower than their letters, in files that are not listed with a reason. */
export function lowLineViolations(
  fileName: string,
  source: string,
  allowList: Readonly<Record<string, string>> = LOW_LINES_ALLOW_LIST,
): string[] {
  if (allowList[fileName] !== undefined) return [];
  return source
    .split("\n")
    .flatMap((text, at) =>
      [...text.matchAll(LOW_LINES), ...text.matchAll(LOW_LINES_WITH_SIZE)].map(
        ([, line]) => `${fileName}:${at + 1}: ${line} (use leading-snug)`,
      ),
    );
}
