/**
 * The rules of what the user chose for roots: how the records make the shown list, and how a change writes them.
 * A record that says nothing any more is removed.
 */
import { MAX_ROOT_NAME_LENGTH, type RootChoiceDto, type RootDto } from "@fdash-app/contracts";
import type { AppRoot } from "../../roots/app-root.ts";

/** The roots with the user's names and the marks of the hidden ones, in their order. */
export function presentRoots(
  roots: readonly RootDto[],
  choices: readonly RootChoiceDto[],
): readonly AppRoot[] {
  const byId = new Map(choices.map((choice) => [choice.rootId, choice]));
  return roots.map((root) => {
    const choice = byId.get(root.path.rootId);
    if (choice === undefined) return root;
    const { hidden, name } = choice;
    return {
      ...root,
      ...(hidden === true ? { hidden } : {}),
      ...(name === undefined ? {} : { label: name, configuredLabel: root.label }),
    };
  });
}

/** The records with the root hidden or shown. */
export function withRootHidden(
  choices: readonly RootChoiceDto[],
  rootId: string,
  hidden: boolean,
): RootChoiceDto[] {
  return changed(choices, rootId, ({ name }) => ({ ...(hidden ? { hidden } : {}), name }));
}

/**
 * The records with the root named `name` (trimmed, at most the longest name); `null`, an empty name and the
 * configured one (`configured`) take the user's name away, so that the root follows the configuration again.
 */
export function withRootName(
  choices: readonly RootChoiceDto[],
  rootId: string,
  name: string | null,
  configured: string,
): RootChoiceDto[] {
  const trimmed = (name?.trim() ?? "").slice(0, MAX_ROOT_NAME_LENGTH).trim();
  const own = trimmed === "" || trimmed === configured ? undefined : trimmed;
  return changed(choices, rootId, ({ hidden }) => ({ ...(hidden === true ? { hidden } : {}), name: own }));
}

function changed(
  choices: readonly RootChoiceDto[],
  rootId: string,
  change: (choice: RootChoiceDto) => { readonly hidden?: boolean; readonly name?: string | undefined },
): RootChoiceDto[] {
  const at = choices.findIndex((choice) => choice.rootId === rootId);
  const { hidden, name } = change(choices[at] ?? { rootId });
  const others = choices.filter((choice) => choice.rootId !== rootId);
  if (hidden === undefined && name === undefined) return others;
  const next = {
    rootId,
    ...(hidden === undefined ? {} : { hidden }),
    ...(name === undefined ? {} : { name }),
  };
  return at === -1 ? [...others, next] : others.toSpliced(at, 0, next);
}
