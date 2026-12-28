import type { ScreenElement, ScreenElementOf } from "@fdash-app/contracts";
import { ClosablePanel, cn, FoldSection, OverflowBar, type OverflowBarItem } from "@fdash-app/ui-kit";
import { areaOf, blocksOf, drawnName, elementOf, fitting, isFolded, placeInBar } from "@fdash-app/web-core";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { buttonInMenu } from "./button-in-menu.ts";
import { type Drawn, useDrawing } from "./drawing.ts";
import { PART, PartMark } from "./focus-keeper.tsx";
import { ScreenBar, ScreenLine } from "./screen-bar.tsx";
import { type BlocksProps, DrawnBlocks, type PartPlace } from "./screen-blocks.tsx";
import { ScreenButton, ScreenButtons, ScreenLink } from "./screen-buttons.tsx";
import { ScreenCheckbox, ScreenFilter, ScreenSelect, ScreenTextField } from "./screen-fields.tsx";
import { ScreenRow } from "./screen-row.tsx";
import { ScreenSplit } from "./screen-split.tsx";
import { ScreenTable } from "./screen-table.tsx";
import { ScreenTextPlace } from "./screen-text-place.tsx";
import { ScreenTextView } from "./screen-text-view.tsx";
import {
  ScreenBanner,
  ScreenCards,
  ScreenFacts,
  ScreenImage,
  ScreenProgress,
  ScreenSnippets,
  ScreenText,
} from "./screen-texts.tsx";
import { ScrolledParts } from "./scrolled-parts.tsx";

/** Draws one element by its type; one that this fdash does not know is left out. */
function Part({
  element,
  fills = false,
  isBelowBar = false,
}: PartPlace & { readonly element: ScreenElement }) {
  switch (element.type) {
    case "section":
      return <ScreenSection element={element} />;
    case "split":
      return <ScreenSplit element={element} column={(ids) => <Area ids={ids} place="screen" />} />;
    case "row":
      return (
        <ScreenRow
          element={element}
          isFilling={fills}
          area={(ids) => <Area ids={ids} />}
          flow={(ids) => <Flow ids={ids} />}
        />
      );
    case "column":
      return fills ? <Area ids={element.children} /> : <Flow ids={element.children} />;
    case "bar":
      return <ScreenBar element={element} />;
    case "line":
      return <ScreenLine element={element} />;
    case "panel":
      return <ScreenPanel element={element} />;
    case "toolbar":
      return <ScreenToolbar element={element} />;
    case "text":
      return <ScreenText element={element} />;
    case "banner":
      return <ScreenBanner element={element} />;
    case "progress":
      return <ScreenProgress element={element} />;
    case "button":
      return <ScreenButton element={element} />;
    case "link":
      return <ScreenLink element={element} />;
    case "textField":
      return <ScreenTextField element={element} />;
    case "checkbox":
      return <ScreenCheckbox element={element} />;
    case "select":
      return <ScreenSelect element={element} />;
    case "filter":
      return <ScreenFilter element={element} />;
    case "table":
      return <ScreenTable element={element} fills={fills} isBelowBar={isBelowBar} />;
    case "textView":
      return <ScreenTextView element={element} fills={fills} isBelowBar={isBelowBar} />;
    case "textPlace":
      return <ScreenTextPlace element={element} />;
    case "cards":
      return <ScreenCards element={element} />;
    case "facts":
      return <ScreenFacts element={element} />;
    case "image":
      return <ScreenImage element={element} />;
    case "snippets":
      return <ScreenSnippets element={element} />;
    // The block they stand in is all there is of them.
    case "spacer":
    case "splitter":
    // web-core puts one of its arrangements in its place.
    case "byRoom":
    // Their places are of their own: the whole screen, its end, in front of it.
    case "details":
    case "screen":
    case "footer":
    case "dialog":
      return null;
  }
}

export function PartOf({ id, ...place }: PartPlace & { readonly id: string }) {
  const element = useDrawing().view.screen.elements.get(id);
  if (element === undefined) return null;
  return (
    <PartMark id={id}>
      <Part element={element} {...place} />
    </PartMark>
  );
}

export const Blocks = (props: BlocksProps) => (
  <DrawnBlocks {...props} part={(id, place) => <PartOf id={id} {...place} />} />
);

/** Parts below each other in a height of their own: bars at both ends stay in sight, what is between them scrolls together. */
export function Area(props: {
  readonly ids: readonly string[];
  readonly place?: "screen" | "area";
  /** Which of the areas in the tab it is. */
  readonly name?: string;
  /** Stands above what scrolls, and scrolls with it. */
  readonly children?: ReactNode;
}) {
  const { ids, place = "area", name = `/${ids[0] ?? ""}`, children } = props;
  const { tabId, view } = useDrawing();
  const { top, blocks, bottom } = areaOf(view.screen, ids, place);
  return (
    <>
      <InSight ids={top} className="border-b" />
      <ScrolledParts tabId={tabId} name={name} blocks={blocks}>
        {children}
        <Blocks blocks={blocks} isBelowBar={top.length > 0 || place === "area"} />
      </ScrolledParts>
      <InSight ids={bottom} className="border-t" />
    </>
  );
}

/** Bars, lines and panels at an end of an area, each with a line towards what scrolls. */
function InSight({ ids, className }: { readonly ids: readonly string[]; readonly className: string }) {
  const { screen } = useDrawing().view;
  return ids.map((id) => (
    <div
      key={drawnName(screen, id)}
      className={cn(
        "min-w-0 shrink-0 border-border",
        className,
        screen.elements.get(id)?.type === "banner" && "px-3 py-2",
      )}
    >
      <PartOf id={id} />
    </div>
  ));
}

/** Parts below each other among others, as high as what is in them. `isTight`: they are bars and lines, which belong together. */
function Flow({ ids, isTight = false }: { readonly ids: readonly string[]; readonly isTight?: boolean }) {
  const { screen } = useDrawing().view;
  return (
    <div className={cn("flex min-w-0 flex-col", !isTight && "gap-3")}>
      <Blocks blocks={blocksOf(screen, ids, "flow")} />
    </div>
  );
}

function ScreenPanel({ element: { id, label, children } }: Drawn<ScreenElementOf<"panel">>) {
  const { t } = useTranslation();
  const { view, dismiss, isActive } = useDrawing();
  const isFlush = children.every((one) =>
    ["bar", "line"].includes(view.screen.elements.get(one)?.type ?? "bar"),
  );
  return (
    <ClosablePanel
      label={label}
      closeLabel={t("screens.closePanel", { label })}
      onClose={() => dismiss(id)}
      takesFocusFrom={(opener) => isActive && opener.closest(`[${PART}]`) !== null}
    >
      <div className={cn("min-w-0 bg-surface", !isFlush && "px-3 py-2")}>
        <Flow ids={children} isTight={isFlush} />
      </div>
    </ClosablePanel>
  );
}

function ScreenSection({ element }: Drawn<ScreenElementOf<"section">>) {
  const { view, typing, width } = useDrawing();
  const { id, collapsed, actions = [] } = element;
  const room = { widthInRem: width, folded: view.folded };
  return (
    <FoldSection
      title={element.title}
      folded={collapsed === undefined ? undefined : isFolded(element, room)}
      onFold={(isFolded) => typing()?.fold(id, isFolded)}
      {...(actions.length === 0 ? {} : { actions: <ScreenButtons ids={actions} /> })}
    >
      <div className="grid min-w-0 gap-3">
        <Blocks blocks={blocksOf(view.screen, element.children, "flow")} />
      </div>
    </FoldSection>
  );
}

function ScreenToolbar({ element }: Drawn<ScreenElementOf<"toolbar">>) {
  const { t } = useTranslation();
  const drawing = useDrawing();
  const { view, front, press } = drawing;
  const items = element.children.flatMap((id): readonly OverflowBarItem[] => {
    const child = view.screen.elements.get(id);
    if (child === undefined) return [];
    const item = { id, content: <Part element={child} />, grows: child.type === "textField" };
    const place = placeInBar(child);
    if (child.type !== "button" || id === front.primary || place === "always") return [item];
    return [{ ...item, menu: buttonInMenu(child, drawing), rare: place === "never" }];
  });
  return (
    <OverflowBar
      label={t("screens.tools")}
      menuLabel={t("screens.more")}
      items={items}
      fits={fitting}
      onMenuSelect={(id) => {
        const button = elementOf(view.screen, id, "button");
        if (button !== undefined) press({ id, button });
      }}
    />
  );
}
