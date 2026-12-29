import type { ScreenElementOf } from "@fdash-app/contracts";
import {
  Button,
  CardList,
  cn,
  FactList,
  FieldGroup,
  Notice,
  Picture,
  ProgressBar,
  type Tone,
  ToneIcon,
  toneText,
} from "@fdash-app/ui-kit";
import { elementOf, textMeaning } from "@fdash-app/web-core";
import { useTranslation } from "react-i18next";
import { type Drawn, useDrawing } from "./drawing.ts";
import { ScreenButton } from "./screen-buttons.tsx";
import { insertAtCaret } from "./snippet-fields.ts";
import { useTones } from "./use-tones.ts";

export function ScreenText({ element }: Drawn<ScreenElementOf<"text">>) {
  const { text } = element;
  const { isTitle, isStrong, isAnnounced, tone: kind } = textMeaning(element);
  const tone = useTones()(kind);
  if (isTitle) return <ScreenTitle text={text} tone={tone} />;
  return (
    <p
      {...(isAnnounced ? { role: "status" } : {})}
      className={cn(
        "m-0 flex max-w-(--fd-prose-width) min-w-0 items-start gap-1.5",
        isStrong && "font-semibold",
        toneText(tone),
      )}
    >
      <ToneIcon tone={tone} />
      <span className="min-w-0 whitespace-pre-line wrap-anywhere">{text}</span>
    </p>
  );
}

/** A heading that the plugin writes among its parts, or in a bar. */
export const ScreenTitle = ({ text, tone }: { readonly text: string; readonly tone: Tone | undefined }) => (
  <h3 title={text} className={cn("m-0 min-w-0 truncate text-base font-semibold", toneText(tone))}>
    <ToneIcon tone={tone} inText />
    {text}
  </h3>
);

export function ScreenBanner({ element }: Drawn<ScreenElementOf<"banner">>) {
  const { view } = useDrawing();
  const tone = useTones();
  const buttons = (element.children ?? []).flatMap((id) => elementOf(view.screen, id, "button") ?? []);
  return (
    <Notice
      tone={tone(element.tone)}
      text={element.text}
      {...(buttons.length === 0
        ? {}
        : { actions: buttons.map((button) => <ScreenButton key={button.id} element={button} />) })}
    />
  );
}

export function ScreenProgress({ element }: Drawn<ScreenElementOf<"progress">>) {
  const { t, i18n } = useTranslation();
  const { id, label, done, total } = element;
  const isKnown = done !== undefined && total !== undefined && total > 0;
  const format = (count: number) => count.toLocaleString(i18n.language);
  return (
    <div className="flex min-w-0 items-center gap-3">
      <div className="grid min-w-0 flex-1 gap-1">
        <span className="flex min-w-0 justify-between gap-3">
          <span className="min-w-0 truncate">{label}</span>
          {done === undefined ? null : (
            <span className="shrink-0 text-muted-fg tabular-nums">
              {isKnown
                ? t("screens.progress", { done: format(done), total: format(total) })
                : done > 0
                  ? format(done)
                  : null}
            </span>
          )}
        </span>
        <ProgressBar label={label} {...(isKnown ? { fraction: done / total } : {})} />
      </div>
      {element.cancellable === true ? (
        <ScreenButton isBare element={{ type: "button", id, label: t("screens.cancel") }} />
      ) : null}
    </div>
  );
}

export function ScreenFacts({ element }: Drawn<ScreenElementOf<"facts">>) {
  const { t } = useTranslation();
  const toneOf = useTones();
  return (
    <FactList
      was={(text) => t("screens.was", { text })}
      items={element.items.map(({ name, value, info, was, tone }, at) => ({
        id: `${at}`,
        label: name,
        value,
        tone: toneOf(tone),
        ...(info === undefined ? {} : { info }),
        ...(was === undefined ? {} : { was }),
      }))}
    />
  );
}

export function ScreenImage({ element }: Drawn<ScreenElementOf<"image">>) {
  const { picture } = useDrawing();
  return (
    <Picture
      source={picture(element.picture)}
      label={element.alt}
      size={element.size ?? "small"}
      {...(element.shape === undefined ? {} : { shape: element.shape })}
    />
  );
}

export function ScreenCards({ element }: Drawn<ScreenElementOf<"cards">>) {
  const { act, isAway, picture, front } = useDrawing();
  const tone = useTones();
  return (
    <CardList
      label={element.label}
      disabled={element.disabled === true}
      resting={isAway}
      numbered={front.numbered === element.id}
      {...(element.pictures === undefined ? {} : { pictures: element.pictures })}
      items={element.items.map((item) => ({
        id: item.key,
        title: item.title,
        selected: item.selected === true,
        ...(item.subtitle === undefined ? {} : { subtitle: item.subtitle }),
        ...(item.text === undefined ? {} : { text: item.text }),
        ...(item.facts === undefined ? {} : { facts: item.facts }),
        ...(item.badge === undefined ? {} : { badge: { text: item.badge, tone: tone(item.badgeTone) } }),
        ...(item.picture === undefined ? {} : { picture: picture(item.picture) }),
      }))}
      onSelect={(row) => act({ type: "open", id: element.id, row })}
    />
  );
}

/** Texts written into the field the user was in last, at its caret. */
export function ScreenSnippets({ element }: Drawn<ScreenElementOf<"snippets">>) {
  const { view, typing, snippets } = useDrawing();
  const insert = (text: string) => {
    const target = snippets.target();
    if (target === undefined) return;
    const field = elementOf(view.screen, target.id, "textField");
    const { before = "", after = "" } = field?.snippets ?? {};
    insertAtCaret(target.control, `${before}${text}${after}`, (value, at) =>
      typing()?.change(target.id, value, at),
    );
  };
  return (
    <FieldGroup label={element.label}>
      <div className="flex min-w-0 flex-wrap gap-1.5">
        {element.items.map(({ text, label, info }) => (
          <Button
            key={text}
            disabled={element.disabled === true}
            {...(label === undefined && info === undefined
              ? {}
              : { title: [label && text, info].filter(Boolean).join(": ") })}
            onClick={() => insert(text)}
            className={cn(label === undefined && "font-mono")}
          >
            {label ?? text}
          </Button>
        ))}
      </div>
    </FieldGroup>
  );
}
