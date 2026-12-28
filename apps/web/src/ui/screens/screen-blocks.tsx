import type { ScreenElement } from "@fdash-app/contracts";
import { cn, Splitter, useSharedHeight } from "@fdash-app/ui-kit";
import { type Block, BlockKeys, drawnName, heightsIn, sizesWith } from "@fdash-app/web-core";
import { Fragment, type ReactNode, useState } from "react";
import { useDrawing } from "./drawing.ts";

export interface PartPlace {
  /** It takes the height that is left. */
  readonly fills?: boolean;
  readonly isBelowBar?: boolean;
}

export interface BlocksProps {
  readonly blocks: readonly Block[];
  readonly isBelowBar?: boolean;
}

/** Marks what stands beside each other: Tab goes on among them when one is a field (`screen-view.tsx`). */
export const ROW_OF_CONTROLS = "data-row-of-controls";

/** Any height will do for the borders until the parts are measured. */
const USUAL_UNITS = 40;

/** The parts that follow each other, arranged by web-core. */
export function DrawnBlocks({
  blocks,
  isBelowBar = false,
  part,
}: BlocksProps & { readonly part: (id: string, place?: PartPlace) => ReactNode }): ReactNode {
  const [names] = useState(() => new BlockKeys());
  const { view, moved, unit, splitterOf } = useDrawing();
  const { screen } = view;
  const { parts, borders } = heightsIn(screen, blocks);
  const isMovable = borders.length > 0;
  const { height, boxOf } = useSharedHeight(isMovable ? parts.map(({ id }) => id) : []);
  // Until it is measured the author's sizes hold.
  const sizes = sizesWith(parts, borders, height === 0 ? USUAL_UNITS : height / unit, moved);
  const nameOf = (id: string) => drawnName(screen, id);
  const keys = names.keysOf(blocks, nameOf);
  return blocks.map((block, at) => {
    if (block.kind === "splitter") {
      const border = sizes.borders.find(({ id }) => id === block.id);
      return border === undefined ? null : (
        <Splitter key={keys[at]} direction="down" className="-mx-3 -mt-3" {...splitterOf(sizes, border)} />
      );
    }
    if (block.kind === "one") {
      const before = blocks[at - 1];
      const isBelowBorder = before?.kind === "splitter";
      const isBelowFilling = isBelowBorder || (before?.kind === "one" && before.fills);
      const element = screen.elements.get(block.id);
      const size = isMovable && height > 0 ? sizes.sizes.get(block.id) : undefined;
      const least = parts.find(({ id }) => id === block.id)?.least;
      return (
        <div
          key={keys[at]}
          {...(isControl(element) ? { [ROW_OF_CONTROLS]: "" } : {})}
          ref={isMovable && block.fills ? boxOf(block.id) : undefined}
          {...heightOf(element, block.fills, {
            isBelowFilling,
            hasLine: !isBelowBorder && !(isBelowBar && at === 0),
            ...(size === undefined ? {} : { shared: { size, least: least ?? 0 } }),
          })}
        >
          {part(block.id, { fills: block.fills, isBelowBar: isBelowBorder || (isBelowBar && at === 0) })}
        </div>
      );
    }
    return (
      <div
        key={keys[at]}
        {...{ [ROW_OF_CONTROLS]: "" }}
        className={
          block.kind === "buttons"
            ? "flex min-w-0 shrink-0 flex-wrap items-start gap-2"
            : "grid min-w-0 shrink-0 grid-cols-[repeat(auto-fit,minmax(min(100%,var(--fd-field-min-width)),1fr))] gap-3"
        }
      >
        {block.ids.map((id) => (
          <Fragment key={nameOf(id)}>{part(id)}</Fragment>
        ))}
      </div>
    );
  });
}

/** Whether it is one control or a line of them, and no area with parts of its own. */
const isControl = (element: ScreenElement | undefined) =>
  element?.type === "toolbar" || (element !== undefined && !("children" in element));

/** How much of the height a part takes: its shares of what is left, at least its units, or what is in it. */
function heightOf(
  element: ScreenElement | undefined,
  fills: boolean,
  {
    isBelowFilling,
    hasLine,
    shared,
  }: {
    readonly isBelowFilling: boolean;
    readonly hasLine: boolean;
    /** Its height among parts whose borders can be moved, in units. */
    readonly shared?: { readonly size: number; readonly least: number };
  },
) {
  if (element?.type === "spacer")
    return { className: "min-h-0 grow-(--share) basis-0", style: { "--share": shared?.size ?? 1 } };
  const isArea = element?.type === "row" || element?.type === "column";
  const shares = shared?.size ?? (isArea ? element.shares : undefined) ?? 1;
  const units = isArea && shared === undefined ? element.units : undefined;
  const least = "[--least-height:calc(var(--units)*var(--fd-unit))]";
  return {
    className: cn(
      "min-w-0",
      units !== undefined && least,
      !fills && (units === undefined ? "shrink-0" : "min-h-(--least-height) shrink-0"),
      fills && "-mx-3 flex flex-col first:-mt-3 last:-mb-3",
      fills &&
        (units !== undefined
          ? "h-(--least-height) shrink-0"
          : cn(
              "grow-(--share) basis-0",
              shared === undefined
                ? "min-h-(--fd-fill-min-height)"
                : "min-h-[calc(var(--least)*var(--fd-unit))]",
            )),
      fills && isBelowFilling && "-mt-3",
      fills && hasLine && isArea && "border-t border-border",
    ),
    style: { "--share": shares, "--units": units, "--least": shared?.least },
  };
}
