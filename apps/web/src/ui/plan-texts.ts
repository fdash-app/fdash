import { formatSegmentDisplay, type PlanDto } from "@fdash-app/contracts";
import type { PathStyle, PlanChange, PlanFilterId } from "@fdash-app/web-core";
import type { TFunction } from "i18next";

/** One operation of a plan in words, paths as the core's system writes them. */
export function operationText(
  t: TFunction,
  paths: PathStyle,
  operation: PlanDto["operations"][number],
): string {
  switch (operation.type) {
    case "writeFile":
      return t(operation.edit === undefined ? "plugins.operation.writeFile" : "plugins.operation.editFile", {
        path: paths.text(operation.path),
      });
    case "mkdir":
    case "delete":
      return t(`plugins.operation.${operation.type}`, { path: paths.text(operation.path) });
    case "copy":
    case "move":
      return t(`plugins.operation.${operation.type}`, {
        from: paths.text(operation.from),
        to: paths.text(operation.to),
      });
    case "rename":
      return t("plugins.operation.rename", {
        path: paths.text(operation.path),
        name: formatSegmentDisplay(operation.newName),
      });
    case "pluginOperation":
      return t("plugins.operation.pluginOperation", {
        operation: operation.operationId,
        plugin: operation.pluginId,
        from: operation.inputs.map((path) => paths.text(path)).join(", "),
        to: operation.declaredOutputs.map((path) => paths.text(path)).join(", "),
      });
  }
}

/** A change with both its values. */
export function changeText(t: TFunction, { label, before, after }: PlanChange): string {
  const none = t("plugins.edit.none");
  return t("plugins.edit.change", { label, before: before ?? none, after: after ?? none });
}

/** Changes on one line; of one that only adds something, what it adds. */
export function shortChanges(t: TFunction, changes: readonly PlanChange[]): string {
  return changes
    .map((change) =>
      change.before === undefined && change.after !== undefined
        ? t("plugins.edit.added", { label: change.label, after: change.after })
        : changeText(t, change),
    )
    .join(" · ");
}

/** What a filter of the preview shows, with how many operations it leaves. */
export const filterText = (t: TFunction, id: PlanFilterId | "all", count: number) =>
  t(`plugins.filter.${id}`, { number: count });
