/**
 * A root as the app shows it: the core's, with what the user chose for it. The list is made once, where it enters the
 * app (`useRoots`, from the modules' `rootPresentations`); names are looked up in the whole list, and only a choice
 * of roots leaves the hidden ones out, with {@link offeredRoots}.
 */
import type { RootDto } from "@fdash-app/contracts";

export interface AppRoot extends RootDto {
  /** Left out of every choice of a root. Paths on it work as before. */
  readonly hidden?: boolean;
  /** The configured name, only where `label` is another one that the user gave. */
  readonly configuredLabel?: string;
}

/** The roots a choice offers, in their order. */
export function offeredRoots<R extends Pick<AppRoot, "hidden">>(roots: readonly R[]): readonly R[] {
  return roots.filter((root) => root.hidden !== true);
}
