import type { ScreenElement, ScreenElementOf, ScreenTone } from "@fdash-app/contracts";
import {
  ControlBar,
  type ControlBarItem,
  type ControlBarProps,
  cn,
  FrameTitle,
  noticeRole,
  ProgressBar,
  SmallLine,
  type SmallLineItem,
  ToneIcon,
  toneText,
} from "@fdash-app/ui-kit";
import { type ScreenDescription, textMeaning } from "@fdash-app/web-core";
import { useTranslation } from "react-i18next";
import { type Drawn, useDrawing } from "./drawing.ts";
import { PartMark } from "./focus-keeper.tsx";
import { PartProblems } from "./part-problems.tsx";
import { ROW_OF_CONTROLS } from "./screen-blocks.tsx";
import { ScreenButton, ScreenLink } from "./screen-buttons.tsx";
import { ScreenFilter, ScreenSelect, ScreenSwitch, ScreenTextField } from "./screen-fields.tsx";
import { ScreenMenu } from "./screen-menu.tsx";
import { ScreenTextPlace } from "./screen-text-place.tsx";
import { ScreenImage, ScreenTitle } from "./screen-texts.tsx";
import { useTones } from "./use-tones.ts";

type Holder<T extends "bar" | "line"> = Drawn<ScreenElementOf<T>>;

/** A line of controls, or a menu that stands alone, which is one too. What is wrong with one of them stands below it. */
export function ScreenBar({ element }: Drawn<ScreenElementOf<"bar"> | ScreenElementOf<"menu">>) {
  const { t } = useTranslation();
  const { screen } = useDrawing().view;
  const parts = element.type === "menu" ? [element] : partsOf(element, screen);
  // A menu says its own name.
  const own =
    element.type === "menu" ? {} : { label: element.label ?? t("screens.tools"), tone: element.tone };
  return (
    <div {...{ [ROW_OF_CONTROLS]: "" }} className="min-w-0 overflow-clip bg-surface px-2">
      <Bar parts={parts} {...own} />
      <PartProblems parts={parts} />
    </div>
  );
}

export const partsOf = (
  { children }: ScreenElementOf<"bar" | "line">,
  screen: ScreenDescription,
): readonly ScreenElement[] => children.flatMap((id) => screen.elements.get(id) ?? []);

/** The parts of a bar, wherever it stands. */
export function Bar(
  props: {
    readonly parts: readonly ScreenElement[];
    readonly tone?: ScreenTone | undefined;
  } & Pick<ControlBarProps, "label" | "place">,
) {
  const { parts, tone, place, label } = props;
  const toneOf = useTones();
  const items = parts.map((part): ControlBarItem => {
    const takes = part.type === "text" && textMeaning(part).isTitle ? "title" : TAKES[part.type];
    return {
      id: part.id,
      content: (
        <PartMark id={part.id}>
          <BarPart element={part} isInHeader={place === "header"} isInTone={tone !== undefined} />
        </PartMark>
      ),
      ...(takes === undefined ? {} : { takes }),
      ...(part.type === "text" || part.type === "banner" ? { letters: part.text.length } : {}),
    };
  });
  return (
    <ControlBar
      items={items}
      tone={toneOf(tone)}
      {...(label === undefined ? {} : { label })}
      {...(place === undefined ? {} : { place })}
    />
  );
}

const TAKES: Partial<Record<ScreenElement["type"], ControlBarItem["takes"]>> = {
  textField: "field",
  select: "choice",
  text: "text",
  banner: "text",
  textPlace: "text",
  menu: "menu",
  spacer: "rest",
};

function BarPart({
  element,
  isInHeader,
  isInTone,
}: {
  readonly element: ScreenElement;
  readonly isInHeader: boolean;
  readonly isInTone: boolean;
}) {
  if (element.type === "button") return <ScreenButton element={element} isBare />;
  if (element.type === "menu") return <ScreenMenu element={element} />;
  if (element.type === "link") return <ScreenLink element={element} />;
  if (element.type === "textField") return <ScreenTextField element={element} isBare />;
  if (element.type === "checkbox") return <ScreenSwitch element={element} />;
  if (element.type === "select") return <ScreenSelect element={element} isBare />;
  if (element.type === "filter") return <ScreenFilter element={element} />;
  if (element.type === "text") return <BarText element={element} isInHeader={isInHeader} />;
  if (element.type === "banner") return <SmallBanner element={element} />;
  if (element.type === "progress") return <SmallProgress element={element} />;
  if (element.type === "image") return <ScreenImage element={{ ...element, size: "line" }} />;
  if (element.type === "textPlace") return <ScreenTextPlace element={element} isInTone={isInTone} />;
  return null;
}

function BarText(props: Drawn<ScreenElementOf<"text">> & { readonly isInHeader: boolean }) {
  const { element, isInHeader } = props;
  const { isTitle, tone } = textMeaning(element);
  const toneOf = useTones();
  if (!isTitle) return <SmallText element={element} />;
  const Title = isInHeader ? FrameTitle : ScreenTitle;
  return <Title text={element.text} tone={toneOf(tone)} />;
}

/** A text of a line or a bar: cut where there is no room, and whole when one rests on it. */
function SmallText({ element, role }: Drawn<ScreenElementOf<"text">> & { readonly role?: string }) {
  const { text } = element;
  const { isTitle, isStrong, isAnnounced, tone: kind } = textMeaning(element);
  const tone = useTones()(kind);
  return (
    <span
      role={role ?? (isAnnounced ? "status" : undefined)}
      title={text}
      className={cn((isStrong || isTitle) && "font-semibold", toneText(tone))}
    >
      <ToneIcon tone={tone} inText />
      {text}
    </span>
  );
}

/** What came of a task, in the place of its progress. */
function SmallBanner({ element: { id, text, tone } }: Drawn<ScreenElementOf<"banner">>) {
  const role = noticeRole(useTones()(tone));
  return <SmallText element={{ type: "text", id, text, tone }} role={role} />;
}

/** A line of small things. */
export function ScreenLine({ element }: Holder<"line">) {
  const { view } = useDrawing();
  const tone = useTones();
  const partOf = (id: string): Omit<SmallLineItem, "id"> | undefined => {
    const part = view.screen.elements.get(id);
    if (part?.type === "text") return { content: <SmallText element={part} />, takes: "text" };
    if (part?.type === "textPlace")
      return {
        content: <ScreenTextPlace element={part} isInTone={element.tone !== undefined} />,
        takes: "text",
      };
    if (part?.type === "banner") return { content: <SmallBanner element={part} />, takes: "text" };
    if (part?.type === "spacer") return { content: null, takes: "rest" };
    if (part?.type === "menu") return { content: <ScreenMenu element={part} />, takes: "menu" };
    if (part?.type === "image")
      return { content: <ScreenImage element={{ ...part, size: "line" }} />, takes: "picture" };
    if (part?.type === "button") return { content: <ScreenButton element={part} isBare size="line" /> };
    if (part?.type === "link") return { content: <ScreenLink element={part} isSmall /> };
    if (part?.type === "progress") return { content: <SmallProgress element={part} isInLine /> };
    return undefined;
  };
  const items = element.children.flatMap((id) => {
    const part = partOf(id);
    return part === undefined ? [] : [{ ...part, id, content: <PartMark id={id}>{part.content}</PartMark> }];
  });
  return (
    <>
      <SmallLine items={items} tone={tone(element.tone)} />
      <div className="px-2">
        <PartProblems parts={partsOf(element, view.screen)} />
      </div>
    </>
  );
}

function SmallProgress({
  element: { id, label, done, total, cancellable },
  isInLine = false,
}: Drawn<ScreenElementOf<"progress">> & { readonly isInLine?: boolean }) {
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
        <ScreenButton
          isBare
          size={isInLine ? "line" : "md"}
          element={{ type: "button", id, label: t("screens.cancel") }}
        />
      ) : null}
    </>
  );
}
