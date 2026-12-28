import type { ScreenElementOf } from "@fdash-app/contracts";
import { cn, DetailsPane, Splitter } from "@fdash-app/ui-kit";
import { elementOf } from "@fdash-app/web-core";
import { Fragment, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { type Drawn, useDrawing } from "./drawing.ts";
import { ScreenButtons } from "./screen-buttons.tsx";

type Ids = readonly string[];

/** Parts beside each other, as wide as web-core says. `area`: in a height of their own; `flow`: as high as what is in them. */
export function ScreenRow({
  element,
  isFilling,
  area,
  flow,
}: Drawn<ScreenElementOf<"row">> & {
  readonly isFilling: boolean;
  readonly area: (ids: Ids) => ReactNode;
  readonly flow: (ids: Ids) => ReactNode;
}) {
  const { rows, view, splitterOf } = useDrawing();
  const { screen } = view;
  const row = rows.get(element.id);
  if (row === undefined) return null;
  const isSpacer = (id: string | undefined) => elementOf(screen, id ?? "", "spacer") !== undefined;
  return (
    <div className={cn("flex min-w-0", isFilling ? "min-h-0 flex-1" : "items-start gap-3")}>
      {row.parts.map(({ id }, at) => {
        const before = row.parts[at - 1]?.id;
        const border = row.borders.find((one) => one.at === at);
        const column = elementOf(screen, id, "column");
        const inside = column?.children ?? [id];
        const details = elementOf(screen, id, "details");
        const hasLine = isFilling && before !== undefined && !isSpacer(id) && !isSpacer(before);
        return (
          <Fragment key={id}>
            {border === undefined ? null : <Splitter {...splitterOf(row, border)} />}
            <div
              style={{ "--units": row.sizes.get(id) }}
              className={cn(
                "min-w-0 shrink basis-[calc(var(--units)*var(--fd-unit))]",
                isFilling && "flex min-h-0 flex-col",
                hasLine && border === undefined && "border-l border-border",
              )}
            >
              {isSpacer(id) ? null : details !== undefined ? (
                <ScreenDetails element={details} area={area} />
              ) : isFilling ? (
                area(inside)
              ) : (
                flow(inside)
              )}
            </div>
          </Fragment>
        );
      })}
    </div>
  );
}

/** What was chosen: a part of a row, or over the whole screen (`covers`). */
export function ScreenDetails({
  element,
  covers = false,
  area,
}: Drawn<ScreenElementOf<"details">> & {
  readonly covers?: boolean;
  readonly area: (ids: Ids) => ReactNode;
}) {
  const { t } = useTranslation();
  const { dismiss, closeByEscape, isActive } = useDrawing();
  const { id, title, actions } = element;
  return (
    <DetailsPane
      title={title}
      {...(actions === undefined ? {} : { actions: <ScreenButtons ids={actions} /> })}
      covers={
        covers
          ? {
              backLabel: t("screens.back"),
              onBack: () => dismiss(id),
              onEscape: () => closeByEscape(id),
              takesBack: isActive,
            }
          : undefined
      }
    >
      {area(element.children)}
    </DetailsPane>
  );
}
