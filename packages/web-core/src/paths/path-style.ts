import {
  formatPathText,
  type PathSegmentDto,
  type VfsPathDto,
  type WindowsPathsDto,
} from "@fdash-app/contracts";

/**
 * How paths are shown to a person, edited and copied. The API, page addresses, storage and keys always carry the text
 * form (`formatPathText`); only what a person reads follows the style, and only the core reads it back. A core that
 * runs on Windows says so (`windowsPaths` of `GET /roots`); it writes and reads the same two styles
 * (`rust/vectors/path-styles.json`).
 */
export interface PathStyle {
  /** Between the folders of a path, and the roots overview on its own. */
  readonly separator: "/" | "\\";
  /** A location; `null`: the roots overview. */
  text(path: VfsPathDto | null): string;
  /** A path in a message, where `names` are its folders and name as the crumbs read them. */
  label(path: VfsPathDto, names: readonly string[]): string;
  /** A path the core names in the text form (`details.path` of an error), as a message shows it. */
  ofTextForm(form: string): string;
}

/** The style of a core that says nothing: the text form. */
export const TEXT_FORM_STYLE: PathStyle = {
  separator: "/",
  text: (path) => (path === null ? "/" : formatPathText(path)),
  label: (_, names) => names.join(" / "),
  ofTextForm: (form) => form,
};

export function pathStyle(windows: WindowsPathsDto | undefined): PathStyle {
  if (windows === undefined) return TEXT_FORM_STYLE;
  const letters = new Map(windows.drives.map(({ letter, rootId }) => [rootId, letter]));
  /** `C:\Users`, for a path on a drive whose names can be written as they are. */
  const onDrive = (path: VfsPathDto): string | undefined => {
    const letter = path.mount === undefined ? letters.get(path.rootId) : undefined;
    if (letter === undefined || !path.segments.every(isPlain)) return undefined;
    // The core trims what is typed at its ends.
    if (/\p{White_Space}$/u.test(path.segments.at(-1) ?? "")) return undefined;
    return `${letter}:\\${path.segments.join("\\")}`;
  };
  const backslashed = (form: string) => (form.includes("\\") ? form : form.replaceAll("/", "\\"));
  /** The same for a path that is at hand as text only: one with an escape or a mount keeps the text form. */
  const ofTextForm = (form: string): string => {
    const [, rootId, ...segments] = form.split("/");
    const plain = !form.includes("%") && !form.includes("//") && segments.every(isPlain);
    const letter = plain && rootId !== undefined ? letters.get(rootId) : undefined;
    return letter === undefined ? backslashed(form) : `${letter}:\\${segments.join("\\")}`;
  };
  return {
    ofTextForm,
    separator: "\\",
    text(path) {
      if (path === null) return "\\";
      const drive = onDrive(path);
      if (drive !== undefined) return drive;
      // What Windows has no path for keeps the text form, with `\` where no name has one.
      return backslashed(formatPathText(path));
    },
    label: (path, names) => onDrive(path) ?? names.join(" \\ "),
  };
}

/** Whether a name is written as it is: text without a separator, a `:` or a control character. */
function isPlain(segment: PathSegmentDto): segment is string {
  if (typeof segment !== "string") return false;
  return [...segment].every((char) => {
    const code = char.codePointAt(0) ?? 0;
    return code >= 0x20 && code !== 0x7f && !"\\/:".includes(char);
  });
}
