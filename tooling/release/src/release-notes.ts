/**
 * Release notes (docs/releasing.md): the section of the version in the changelog of its line, then the API version and
 * the image names.
 */
export interface NotesInput {
  readonly title: string;
  /** What the changelog says about the version. */
  readonly changes: string;
  readonly apiVersion: string;
  /** Image references this release publishes, `name:tag`. */
  readonly images: readonly string[];
  /** The core version a desktop release embeds (absent for a server release). */
  readonly coreVersion?: string;
}

/** Of a version without a line, as when only what fdash is made with changed. */
const NOTHING = "Nothing that you would notice changed.";

/** The code blocks of a text, also those in a list. */
const EXAMPLE = /(^ *```[\s\S]*?^ *```$)/m;

/**
 * Joins wrapped lines: GitHub breaks the text of a release at every line end, unlike that of a file. The lines of an example
 * stay as they are.
 */
function unwrapped(text: string): string {
  const join = (part: string) => part.replace(/(?<=^(?!#).*\S)\n(?=[^\n#])(?!\s*- )\s*/gm, " ");
  return text
    .split(EXAMPLE)
    .map((part) => (EXAMPLE.test(part) ? part : join(part)))
    .join("");
}

export function renderReleaseNotes(input: NotesInput): string {
  return [
    `# ${input.title}`,
    "",
    // The groups stand right below the title here, not below a version.
    unwrapped(input.changes === "" ? NOTHING : input.changes).replace(/^### /gm, "## "),
    "",
    "## Versions and images",
    "",
    ...(input.coreVersion === undefined ? [] : [`- Embedded core: ${input.coreVersion}`]),
    `- API version: ${input.apiVersion}`,
    ...input.images.map((image) => `- \`${image}\``),
    "",
  ].join("\n");
}
