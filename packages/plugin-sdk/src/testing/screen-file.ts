import { fromRuntimePath, type ScreenFile } from "@fdash-app/contracts";
import type { ScreenItem } from "../screen/screen.ts";

/** A file as fdash hands it to a screen. */
export const screenFile = ({ path, displayName, kind }: ScreenItem): ScreenFile => ({
  path: fromRuntimePath(path),
  displayName,
  kind,
});
