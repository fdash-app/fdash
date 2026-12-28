/** What became of a package whose installation the core did not confirm: the list of plugins may tell. */
import type { PluginDto, StagedPluginDto } from "@fdash-app/contracts";
import type { CoreClientError } from "../ports/index.ts";

/** Where the version of a package is: it waits for the restart, is installed, or neither. */
type Place = "waiting" | "installed" | "nowhere";

export interface InstallFound {
  readonly place: Exclude<Place, "nowhere">;
  /** This package brought it there; otherwise another one of the same version may have. */
  readonly isOwn: boolean;
}

const versionOf = ({ plugin }: StagedPluginDto) => `${plugin.id} ${plugin.version}`;

export function placeOf(plugins: readonly PluginDto[], { plugin }: StagedPluginDto): Place {
  const known = plugins.find(({ id }) => id === plugin.id);
  const { pending } = known ?? {};
  if (pending !== undefined && pending.kind !== "remove" && pending.version === plugin.version)
    return "waiting";
  // One that is installed at the next start is listed with its version already.
  return known?.version === plugin.version && pending?.kind !== "install" ? "installed" : "nowhere";
}

/** The packages that this page asked about and sent, to tell a lost answer from a failed installation. */
export class InstallAnswers {
  /** Where the version of a package was when it was asked about, by token; missing when no list was there. */
  readonly #before = new Map<string, Place>();
  /** The first package of a version that was sent, and whether its answer is still to come. */
  readonly #sent = new Map<string, { readonly token: string; readonly isOnItsWay: boolean }>();

  asked(staged: StagedPluginDto, plugins: readonly PluginDto[] | undefined): void {
    if (plugins === undefined) return;
    const place = placeOf(plugins, staged);
    this.#before.set(staged.token, place);
    // The one sent before was taken back.
    if (place === "nowhere" && this.#sent.get(versionOf(staged))?.isOnItsWay === false)
      this.#sent.delete(versionOf(staged));
  }

  sent(staged: StagedPluginDto): void {
    this.#mark(staged, true);
  }

  answered(staged: StagedPluginDto): void {
    this.#mark(staged, false);
  }

  /** `plugins`: the list after the failure. `undefined`: the package was not installed. */
  found(
    staged: StagedPluginDto,
    error: CoreClientError,
    plugins: readonly PluginDto[],
  ): InstallFound | undefined {
    const place = placeOf(plugins, staged);
    const before = this.#before.get(staged.token);
    if (place === "nowhere" || (place === "installed" && before === "installed")) return undefined;
    // The core knows a package no more once it was installed, so a second try is answered like this.
    const isAnswerLost = error.kind !== "api" || error.code === "NOT_FOUND";
    const isNew = before === "nowhere" || (before === "installed" && place === "waiting");
    const isOnlyOne = this.#sent.get(versionOf(staged))?.token === staged.token;
    return { place, isOwn: isAnswerLost && isNew && isOnlyOne };
  }

  #mark(staged: StagedPluginDto, isOnItsWay: boolean): void {
    const { token } = this.#sent.get(versionOf(staged)) ?? staged;
    if (token === staged.token) this.#sent.set(versionOf(staged), { token, isOnItsWay });
  }
}
