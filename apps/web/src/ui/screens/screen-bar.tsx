import type { ScreenElement, ScreenElementOf } from "@fdash-app/contracts";
import {
  ControlBar,
  type ControlBarItem,
  type ControlBarProps,
  cn,
  FrameTitle,
  ProgressBar,
  SmallLine,
  type SmallLineItem,
  ToneIcon,
  toneText,
} from "@fdash-app/ui-kit";
import { elementOf, type ScreenDescription } from "@fdash-app/web-core";
import { useTranslation } from "react-i18next";
import { type Drawn, useDrawing } from "./drawing.ts";
import { PartMark } from "./focus-keeper.tsx";
import { PartProblems } from "./part-problems.tsx";
import { ROW_OF_CONTROLS } from "./screen-blocks.tsx";
import { ScreenButton, ScreenLink } from "./screen-buttons.tsx";
import { ScreenFilter, ScreenSelect, ScreenSwitch, ScreenTextField } from "./screen-fields.tsx";
import { ScreenMenu } from "./screen-menu.tsx";
import { ScreenTextPlace } from "./screen-text-place.tsx";
import { ScreenTitle } from "./screen-texts.tsx";

type Holder<T extends "bar" | "line"> = Drawn<ScreenElementOf<T>>;

/** A line of controls, or a menu that stands alone, which is one too. What is wrong with one of them stands below it. */
export function ScreenBar({ element }: Drawn<ScreenElementOf<"bar"> | ScreenElementOf<"menu">>) {
  const { t } = useTranslation();
  const { screen } = useDrawing().view;
  const parts = element.type === "menu" ? [element] : partsOf(element, screen);
  // A menu says its own name.
  const label = element.type === "menu" ? undefined : (element.label ?? t("screens.tools"));
  return (
    <div {...{ [ROW_OF_CONTROLS]: "" }} className="min-w-0 overflow-clip bg-surface px-2">
      <Bar parts={parts} {...(label === undefined ? {} : { label })} />
      <PartProblems parts={parts} />
    </div>
  );
}

export const partsOf = (
  { children }: ScreenElementOf<"bar">,
  screen: ScreenDescription,
): readonly ScreenElement[] => children.flatMap((id) => screen.elements.get(id) ?? []);

/** The parts of a bar, wherever it stands. */
export function Bar(
  props: { readonly parts: readonly ScreenElement[] } & Pick<ControlBarProps, "label" | "place">,
) {
  const { parts, place, label } = props;
  const items = parts.map((part): ControlBarItem => {
    const takes = part.type === "text" && part.style === "title" ? "title" : TAKES[part.type];
    return {
      id: part.id,
      content: (
        <PartMark id={part.id}>
          <BarPart element={part} isInHeader={place === "header"} />
        </PartMark>
      ),
      ...(takes === undefined ? {} : { takes }),
      ...(part.type === "text" ? { letters: part.text.length } : {}),
    };
  });
  return (
    <ControlBar
      items={items}
      {...(label === undefined ? {} : { label })}
      {...(place === undefined ? {} : { place })}
    />
  );
}

const TAKES: Partial<Record<ScreenElement["type"], ControlBarItem["takes"]>> = {
  textField: "field",
  select: "choice",
  text: "text",
  textPlace: "text",
  menu: "menu",
  spacer: "rest",
};

function BarPart({ element, isInHeader }: { readonly element: ScreenElement; readonly isInHeader: boolean }) {
  if (element.type === "button") return <ScreenButton element={element} isBare />;
  if (element.type === "menu") return <ScreenMenu element={element} />;
  if (element.type === "link") return <ScreenLink element={element} />;
  if (element.type === "textField") return <ScreenTextField element={element} isBare />;
  if (element.type === "checkbox") return <ScreenSwitch element={element} />;
  if (element.type === "select") return <ScreenSelect element={element} isBare />;
  if (element.type === "filter") return <ScreenFilter element={element} />;
  if (element.type === "text" && element.style === "title")
    return isInHeader ? <FrameTitle text={element.text} /> : <ScreenTitle text={element.text} />;
  if (element.type === "text") return <SmallText element={element} />;
  if (element.type === "textPlace") return <ScreenTextPlace element={element} />;
  return null;
}

/** A text of a line or a bar: cut where there is no room, and whole when one rests on it. */
function SmallText({ element: { text, tone, style } }: Drawn<ScreenElementOf<"text">>) {
  return (
    <span
      {...(style === "status" ? { role: "status" } : {})}
      title={text}
      className={cn(
        style === "quiet" && "text-muted-fg",
        (style === "strong" || style === "title") && "font-semibold",
        toneText(tone),
      )}
    >
      <ToneIcon tone={tone} inText />
      {text}
    </span>
  );
}

/** A line of small things. */
export function ScreenLine({ element }: Holder<"line">) {
  const { view } = useDrawing();
  const partOf = (id: string): Omit<SmallLineItem, "id"> | undefined => {
    const part = view.screen.elements.get(id);
    if (part?.type === "text") return { content: <SmallText element={part} />, takes: "text" };
    if (part?.type === "textPlace") return { content: <ScreenTextPlace element={part} />, takes: "text" };
    if (part?.type === "spacer") return { content: null, takes: "rest" };
    if (part?.type === "button") return { content: <ScreenButton element={part} isBare size="line" /> };
    if (part?.type === "link") return { content: <ScreenLink element={part} isSmall /> };
    if (part?.type === "progress") return { content: <SmallProgress element={part} /> };
    return undefined;
  };
  const items = element.children.flatMap((id) => {
    const part = partOf(id);
    return part === undefined ? [] : [{ ...part, id, content: <PartMark id={id}>{part.content}</PartMark> }];
  });
  const failed = element.children.flatMap((id) => elementOf(view.screen, id, "button") ?? []);
  const { t } = useTranslation();
  return (
    <>
      <SmallLine items={items} />
      {failed.map(({ id, label, name, error }) =>
        error === undefined ? null : (
          <p key={id} role="alert" className="m-0 px-2 pb-1 text-meta wrap-anywhere text-danger">
            {name ?? label}: {t("screens.pressFailed", { message: error })}
          </p>
        ),
      )}
    </>
  );
}

function SmallProgress({
  element: { id, label, done, total, cancellable },
}: Drawn<ScreenElementOf<"progress">>) {
  const { t } = useTranslation();
  const isKnown = done !== undefined && total !== undefined && total > 0;
  return (
    <>
      <span className="flex min-w-0 items-center gap-2">
        <span className="truncate">{label}</span>
        <ProgressBar
          label={label}
          className="w-(--fd-bar-field-least)"
          {...(isKnown ? { fraction: done / total } : {})}
        />
      </span>
      {cancellable === true ? (
        <ScreenButton isBare size="line" element={{ type: "button", id, label: t("screens.cancel") }} />
      ) : null}
    </>
  );
}
