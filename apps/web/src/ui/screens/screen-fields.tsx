import type { ScreenElementOf } from "@fdash-app/contracts";
import {
  ariaKeys,
  Button,
  Checkbox,
  cn,
  type DescribedControl,
  DescribedField,
  FilterBar,
  Icon,
  IconButton,
  Input,
  Select,
  TextArea,
} from "@fdash-app/ui-kit";
import { buttonOfEnter, elementOf } from "@fdash-app/web-core";
import { type KeyboardEvent, useCallback, useRef } from "react";
import { useTranslation } from "react-i18next";
import { draftProblemText } from "../../features/screens/draft-problem.ts";
import { iconOf } from "./button-icon.ts";
import { type Drawn, useDrawing } from "./drawing.ts";
import { shownValue } from "./shown-value.ts";
import { useAskedFocus } from "./use-asked-focus.ts";
import { useTones } from "./use-tones.ts";
import { useTypedAt } from "./use-typed-at.ts";

function useError({ id, error }: { readonly id: string; readonly error?: string | undefined }) {
  const { t } = useTranslation();
  const problem = useDrawing().view.drafts.get(id)?.problem;
  return problem === undefined ? error : draftProblemText(t, problem);
}

/** In a bar: its label is read out only, and whoever draws the bar says what is wrong. */
interface Bare {
  readonly isBare?: boolean;
}

/** As high as the buttons beside it; the bar gives it the finger's room above and below. */
const BESIDE_BUTTONS = "coarse:min-h-control";

export function ScreenTextField({ element, isBare = false }: Drawn<ScreenElementOf<"textField">> & Bare) {
  const { id, kind, label, snippets: takesSnippets } = element;
  const { view, front, typing, press, submit, snippets, heldKey, enterOfShortcut, keysOf } = useDrawing();
  const { t } = useTranslation();
  const error = useError(element);
  const control = useRef<HTMLInputElement | HTMLTextAreaElement | null>(null);
  const place = useTypedAt({
    control,
    id,
    isMultiline: element.multiline === true,
    draft: view.drafts.get(id),
    value: element.value,
    typing: typing(),
  });
  const isTarget = takesSnippets !== undefined;
  const made = useCallback(
    (made: HTMLInputElement | HTMLTextAreaElement | null) => {
      control.current = made;
      if (isTarget) snippets.set(id, made);
    },
    [id, isTarget, snippets],
  );
  useAskedFocus(id, control);
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== "Enter" || event.nativeEvent.isComposing) return;
    if (enterOfShortcut(event, element)) return;
    // In a text of several lines Enter begins a new one.
    if (element.multiline === true && !event.ctrlKey && !event.metaKey) return;
    event.preventDefault();
    event.stopPropagation();
    const what = `Enter in ${id}`;
    if (!event.repeat) heldKey.begin(what);
    if (element.submits === true || element.act !== undefined) {
      if (heldKey.isFor(what)) submit(element, event.repeat);
      return;
    }
    if (event.repeat) return;
    const button = elementOf(view.screen, buttonOfEnter(view.screen, id, front) ?? "", "button");
    if (button !== undefined) press({ id: button.id, button });
  };
  const isSearch = kind === "search";
  const { mixed, suggestions } = element;
  const keys = keysOf(element.shortcut);
  const placeholder =
    mixed === true ? t("screens.mixed") : (element.placeholder ?? (isSearch || isBare ? label : undefined));
  const props = (described: DescribedControl) => ({
    ...described,
    ref: made,
    value: shownValue(view, element),
    disabled: element.disabled === true,
    onChange: ({ target }: { readonly target: HTMLInputElement | HTMLTextAreaElement }) =>
      typing()?.change(id, target.value, place.typedAt(target)),
    onFocus: () => snippets.entered(id),
    onKeyDown,
    ...(keys[0] === undefined ? {} : { "aria-keyshortcuts": ariaKeys(keys), title: `${label} (${keys[0]})` }),
    ...(placeholder === undefined ? {} : { placeholder }),
    ...(element.maxLength === undefined ? {} : { maxLength: element.maxLength }),
    ...(element.required === true ? { "aria-required": true } : {}),
    ...(kind === undefined
      ? {}
      : { spellCheck: false, autoComplete: "off", autoCapitalize: "off", autoCorrect: "off" }),
  });
  return (
    <DescribedField
      label={label}
      info={element.info}
      error={error}
      labelled={isSearch || isBare ? "hidden" : "above"}
      isBare={isBare}
    >
      {(described) =>
        element.multiline === true && !isBare ? (
          <TextArea
            {...props(described)}
            className={cn("field-sizing-content max-h-[40dvh]", kind === "code" && "font-mono")}
          />
        ) : (
          <Input
            {...props(described)}
            {...(suggestions === undefined ? {} : { suggestions })}
            type={isSearch ? "search" : "text"}
            {...(kind === "number" ? { inputMode: "decimal" as const } : {})}
            className={cn(kind === "code" && "font-mono", isBare && BESIDE_BUTTONS)}
          />
        )
      }
    </DescribedField>
  );
}

export function ScreenCheckbox({ element }: Drawn<ScreenElementOf<"checkbox">>) {
  const { view, typing, keysOf } = useDrawing();
  const control = useRef<HTMLInputElement>(null);
  useAskedFocus(element.id, control);
  return (
    <DescribedField label={element.label} info={element.info} error={useError(element)} labelled="own">
      {() => (
        <Checkbox
          ref={control}
          keyShortcuts={keysOf(element.shortcut)}
          label={element.label}
          checked={shownValue(view, element)}
          disabled={element.disabled === true}
          onCheckedChange={(checked) => typing()?.change(element.id, checked)}
        />
      )}
    </DescribedField>
  );
}

/** A check box in a bar: a button that stays pressed. `isInMenu`: its icon stands for it, if it has one. */
export function ScreenSwitch({
  element,
  isInMenu = false,
}: Drawn<ScreenElementOf<"checkbox">> & { readonly isInMenu?: boolean }) {
  const { view, typing, keysOf } = useDrawing();
  const { id, label, info, icon, disabled, shortcut } = element;
  const control = useRef<HTMLButtonElement>(null);
  useAskedFocus(id, control);
  const keys = keysOf(shortcut);
  const named = keys[0] === undefined ? label : `${label} (${keys[0]})`;
  const isOn = shownValue(view, element);
  return (
    <DescribedField label={label} info={info} error={useError(element)} labelled="own" isBare>
      {({ "aria-describedby": described }) => {
        const shared = {
          ref: control,
          "aria-pressed": isOn,
          "aria-describedby": described,
          disabled: disabled === true,
          "aria-keyshortcuts": ariaKeys(keys),
          onClick: () => typing()?.change(id, !isOn),
          className: cn("max-w-full", isOn && "border-accent bg-selected-bg hover:bg-selected-bg"),
        };
        if (isInMenu && icon !== undefined)
          return (
            // Nothing else shows its name.
            <IconButton {...shared} label={label} title={info === undefined ? named : `${named}: ${info}`}>
              <Icon name={iconOf(icon)} />
            </IconButton>
          );
        const title = keys[0] === undefined ? info : `${info ?? label} (${keys[0]})`;
        return (
          <Button {...shared} {...(title === undefined ? {} : { title })}>
            {icon === undefined ? null : (
              <Icon name={iconOf(icon)} className="size-(--fd-inline-icon-size)" />
            )}
            <span className="truncate">{label}</span>
          </Button>
        );
      }}
    </DescribedField>
  );
}

export function ScreenSelect({ element, isBare = false }: Drawn<ScreenElementOf<"select">> & Bare) {
  const { view, typing, keysOf } = useDrawing();
  const value = shownValue(view, element);
  const keys = keysOf(element.shortcut);
  const tip = keys[0] === undefined ? (isBare ? element.label : undefined) : `${element.label} (${keys[0]})`;
  const isKnown = element.options.some(({ key }) => key === value);
  const control = useRef<HTMLSelectElement>(null);
  useAskedFocus(element.id, control);
  return (
    <DescribedField
      label={element.label}
      info={element.info}
      error={useError(element)}
      labelled={isBare ? "hidden" : "above"}
      isBare={isBare}
    >
      {(described) => (
        <Select
          {...described}
          ref={control}
          aria-keyshortcuts={ariaKeys(keys)}
          {...(tip === undefined ? {} : { title: tip })}
          {...(isBare ? { className: BESIDE_BUTTONS } : {})}
          value={value}
          disabled={element.disabled === true}
          onChange={(event) => typing()?.change(element.id, event.target.value)}
        >
          {isKnown ? null : <option value={value} />}
          {element.options.map(({ key, label }) => (
            <option key={key} value={key}>
              {label}
            </option>
          ))}
        </Select>
      )}
    </DescribedField>
  );
}

export function ScreenFilter({ element }: Drawn<ScreenElementOf<"filter">>) {
  const { i18n } = useTranslation();
  const toneOf = useTones();
  const { view, typing, keysOf } = useDrawing();
  const control = useRef<HTMLDivElement>(null);
  useAskedFocus(element.id, control);
  return (
    <FilterBar
      ref={control}
      keyShortcuts={keysOf(element.shortcut)}
      label={element.label}
      chosen={shownValue(view, element)}
      disabled={element.disabled === true}
      choices={element.options.map(({ key, label, count, tone }) => ({
        id: key,
        label,
        ...(count === undefined ? {} : { count: count.toLocaleString(i18n.language) }),
        tone: toneOf(tone),
      }))}
      onSelect={(key) => typing()?.change(element.id, key)}
    />
  );
}
