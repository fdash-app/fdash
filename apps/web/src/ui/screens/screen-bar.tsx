import type { ScreenElement, ScreenElementOf } from "@fdash-app/contracts";
import {
  cn,
  FittedBar,
  type FittedBarItem,
  type MenuItem,
  ProgressBar,
  SmallLine,
  type SmallLineItem,
  ToneIcon,
  toneText,
} from "@fdash-app/ui-kit";
import { elementOf, fitting, placeInBar } from "@fdash-app/web-core";
import type { TFunction } from "i18next";
import { useTranslation } from "react-i18next";
import { draftProblemText } from "../../features/screens/draft-problem.ts";
import { openExternalPage } from "../../infrastructure/external-page.ts";
import { buttonInMenu } from "./button-in-menu.ts";
import { type Drawing, type Drawn, useDrawing } from "./drawing.ts";
import { PartMark } from "./focus-keeper.tsx";
import { ROW_OF_CONTROLS } from "./screen-blocks.tsx";
import { ScreenButton, ScreenLink } from "./screen-buttons.tsx";
import { ScreenFilter, ScreenSelect, ScreenSwitch, ScreenTextField } from "./screen-fields.tsx";
import { ScreenTextPlace } from "./screen-text-place.tsx";

type Holder<T extends "bar" | "line"> = Drawn<ScreenElementOf<T>>;

/** A line of controls. What is wrong with one of them stands below it, also for those in its menu. */
export function ScreenBar({ element }: Holder<"bar">) {
  const { t } = useTranslation();
  const drawing = useDrawing();
  const parts = element.children.flatMap((id) => drawing.view.screen.elements.get(id) ?? []);
  /** What the items of the menu do, by their ids. */
  const does = new Map<string, () => void>();
  const items = parts.map((part): FittedBarItem => {
    const menu = inMenu(part, drawing, does);
    const isMain = part.id === drawing.front.primary;
    const place = placeInBar(part);
    const takes = TAKES[part.type];
    return {
      id: part.id,
      content: (
        <PartMark id={part.id}>
          <BarPart element={part} />
        </PartMark>
      ),
      ...(takes === undefined ? {} : { takes }),
      ...(menu === undefined ? {} : { menu }),
      ...(isMain ? { leaves: "last" } : place === "always" ? { leaves: "later" } : {}),
      ...(!isMain && place === "never" ? { rare: true } : {}),
    };
  });
  const problems = parts.flatMap((part) => problemOf(part, drawing, t));
  return (
    <div {...{ [ROW_OF_CONTROLS]: "" }} className="min-w-0 overflow-clip bg-surface px-2">
      <FittedBar
        label={element.label ?? t("screens.tools")}
        menuLabel={t("screens.more")}
        items={items}
        fits={fitting}
        onMenuSelect={(id) => does.get(id)?.()}
      />
      {problems.map(({ id, text }) => (
        <p key={id} role="alert" className="m-0 pb-1 text-meta wrap-anywhere text-danger">
          {text}
        </p>
      ))}
    </div>
  );
}

const TAKES: Partial<Record<ScreenElement["type"], FittedBarItem["takes"]>> = {
  textField: "field",
  select: "choice",
  text: "text",
  textPlace: "text",
  spacer: "rest",
};

function BarPart({ element }: { readonly element: ScreenElement }) {
  if (element.type === "button") return <ScreenButton element={element} isBare />;
  if (element.type === "link") return <ScreenLink element={element} />;
  if (element.type === "textField") return <ScreenTextField element={element} isBare />;
  if (element.type === "checkbox") return <ScreenSwitch element={element} />;
  if (element.type === "select") return <ScreenSelect element={element} isBare />;
  if (element.type === "filter") return <ScreenFilter element={element} />;
  if (element.type === "text") return <SmallText element={element} />;
  if (element.type === "textPlace") return <ScreenTextPlace element={element} />;
  return null;
}

/** What stands for a part in the menu; nothing for one that no menu can hold. */
function inMenu(
  part: ScreenElement,
  drawing: Drawing,
  does: Map<string, () => void>,
): Omit<MenuItem, "id"> | undefined {
  const { view, press, typing, keysOf } = drawing;
  const keysIn = (name: string | undefined) => {
    const [shortcut] = keysOf(name);
    return shortcut === undefined ? {} : { shortcut };
  };
  if (part.type === "button") {
    const { id } = part;
    does.set(id, () => press({ id, button: part }));
    return buttonInMenu(part, drawing);
  }
  if (part.type === "checkbox") {
    const checked = view.drafts.get(part.id)?.value ?? part.value;
    does.set(part.id, () => typing()?.change(part.id, checked !== true));
    return {
      label: part.label,
      checked: checked === true,
      disabled: part.disabled === true,
      ...keysIn(part.shortcut),
    };
  }
  if (part.type === "link") {
    does.set(part.id, () => openExternalPage(part.url));
    return { label: part.label };
  }
  if (part.type === "select" || part.type === "filter") {
    const chosen = view.drafts.get(part.id)?.value ?? part.value;
    const isOff = part.disabled === true;
    const children = part.options.map(({ key, label }) => {
      const id = JSON.stringify([part.id, key]);
      does.set(id, () => typing()?.change(part.id, key));
      return { id, label, checked: key === chosen, oneOfSeveral: true, disabled: isOff };
    });
    return { label: part.label, children };
  }
  return undefined;
}

function problemOf(
  part: ScreenElement,
  { view }: Drawing,
  t: TFunction,
): { readonly id: string; readonly text: string }[] {
  if (part.type === "button")
    return part.error === undefined
      ? []
      : [
          {
            id: part.id,
            text: `${part.name ?? part.label}: ${t("screens.pressFailed", { message: part.error })}`,
          },
        ];
  if (part.type !== "textField" && part.type !== "checkbox" && part.type !== "select") return [];
  const problem = view.drafts.get(part.id)?.problem;
  const text = problem === undefined ? part.error : draftProblemText(t, problem);
  return text === undefined ? [] : [{ id: part.id, text: `${part.label}: ${text}` }];
}

/** A text of a line or a bar: cut where there is no room, and whole when one rests on it. */
function SmallText({ element: { text, tone, style } }: Drawn<ScreenElementOf<"text">>) {
  return (
    <span
      {...(style === "status" ? { role: "status" } : {})}
      title={text}
      className={cn(
        style === "quiet" && "text-muted-fg",
        style === "strong" && "font-semibold",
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
