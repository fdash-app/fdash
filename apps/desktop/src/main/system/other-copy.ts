import type { ClipboardFiles } from "./system-clipboard.ts";

export interface OtherCopyDeps {
  readonly readFile: (file: string, encoding: "utf8") => Promise<string>;
  readonly rm: (file: string) => Promise<void>;
}

/**
 * For the tests of the app from source alone: what a test put into `file`, as `{ mode, paths }`, is what another
 * program copied. It is taken once; without the file there is nothing new.
 */
export async function takeOtherCopy(file: string, deps: OtherCopyDeps): Promise<ClipboardFiles | undefined> {
  let text: string;
  try {
    text = await deps.readFile(file, "utf8");
  } catch {
    return undefined;
  }
  await deps.rm(file);
  return JSON.parse(text) as ClipboardFiles;
}
