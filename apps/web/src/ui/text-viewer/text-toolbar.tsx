import type { TextFrameDto, TextPanelViewDto, TextToolDto, TextToolViewDto } from "@fdash-app/contracts";
import { Button, cn, Input } from "@fdash-app/ui-kit";
import type { Ref } from "react";
import { useTranslation } from "react-i18next";
import type { Say } from "./said.ts";

/** Buttons whose text is no name: signs, or shorter than what they do. */
const NAMED_BY_LABEL: ReadonlySet<TextToolDto> = new Set([
  "line",
  "numbers",
  "previous",
  "next",
  "matchCase",
  "close",
]);
const OPENS_PANEL: ReadonlySet<TextToolDto> = new Set(["find", "line"]);
const SWITCHES: ReadonlySet<TextToolDto> = new Set(["numbers", "wrap", "follow", "matchCase"]);

/** In a narrow panel it has a row of its own, so that what is said has room and does not move the text. */
const FIND_FIELD = "max-w-96 min-w-48 flex-1 @max-2xl:max-w-none @max-2xl:basis-full";

const BAR =
  "flex min-h-bar flex-wrap items-center gap-x-2 gap-y-1 border-b border-border bg-surface px-2 py-bar-pad text-meta";

function Tool({
  view,
  onTool,
}: {
  readonly view: TextToolViewDto;
  readonly onTool: (tool: TextToolDto) => void;
}) {
  const { t } = useTranslation();
  const { tool, key, isOn } = view;
  const label = t(`textViewer.tools.${tool}.label`);
  return (
    <Button
      title={key === null ? label : `${label} (${key})`}
      {...(NAMED_BY_LABEL.has(tool) ? { "aria-label": label } : {})}
      {...(OPENS_PANEL.has(tool) ? { "aria-expanded": isOn } : {})}
      {...(SWITCHES.has(tool) ? { "aria-pressed": isOn } : {})}
      className={cn(isOn && "border-accent bg-selected-bg")}
      onClick={() => onTool(tool)}
    >
      {t(`textViewer.tools.${tool}.text`)}
    </Button>
  );
}

/** The line over the text: what the file is, where the reader is, and what can be done with it. */
export function TextToolbar({
  frame: { status, place, note, tools },
  say,
  onTool,
}: {
  readonly frame: TextFrameDto;
  readonly say: Say;
  readonly onTool: (tool: TextToolDto) => void;
}) {
  const { t } = useTranslation();
  const retry: TextToolViewDto = { tool: "retry", key: null, isOn: false };
  return (
    <div className={cn(BAR, "text-muted-fg")}>
      <p role="status" aria-label={t("textViewer.file")} className="m-0 min-w-0">
        {say(status)}
      </p>
      {place.length === 0 ? null : (
        <p data-testid="text-place" className="m-0 min-w-0">
          {place.map(say).join(" · ")}
        </p>
      )}
      {note === null ? null : (
        <p role="note" className="m-0 min-w-0 text-fg">
          {say(note.said)}
        </p>
      )}
      {note?.isFailure === true ? <Tool view={retry} onTool={onTool} /> : null}
      <div className="ml-auto flex flex-wrap items-center gap-1">
        {tools.map((tool) => (
          <Tool key={tool.tool} view={tool} onTool={onTool} />
        ))}
      </div>
    </div>
  );
}

/** Find or Go to line. */
export function TextPanel({
  view: { panel, text, tools, outcome },
  say,
  field,
  onEdited,
  onTool,
}: {
  readonly view: TextPanelViewDto;
  readonly say: Say;
  readonly field: Ref<HTMLInputElement>;
  readonly onEdited: (text: string) => void;
  readonly onTool: (tool: TextToolDto) => void;
}) {
  const { t } = useTranslation();
  const label = t(`textViewer.panels.${panel}`);
  const isLine = panel === "line";
  const before = tools.filter(({ tool }) => tool !== "stop" && tool !== "close");
  const after = tools.filter(({ tool }) => tool === "stop" || tool === "close");
  return (
    <section aria-label={label} className={cn(BAR, "@container")}>
      {isLine ? <span aria-hidden="true">{label}</span> : null}
      <Input
        ref={field}
        aria-label={label}
        value={text}
        maxLength={1000}
        autoComplete="off"
        autoCapitalize="off"
        spellCheck={false}
        inputMode={isLine ? "numeric" : "text"}
        enterKeyHint={isLine ? "go" : "search"}
        className={isLine ? "w-32" : FIND_FIELD}
        onChange={(event) => onEdited(event.target.value)}
      />
      {before.map((tool) => (
        <Tool key={tool.tool} view={tool} onTool={onTool} />
      ))}
      <span role="status" aria-label={label} className="min-w-0 flex-auto text-muted-fg">
        {outcome === null ? null : say(outcome)}
      </span>
      {after.map((tool) => (
        <Tool key={tool.tool} view={tool} onTool={onTool} />
      ))}
    </section>
  );
}
