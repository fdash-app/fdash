import { Button, cn, Input } from "@fdash-app/ui-kit";
import { useEffect, useRef } from "react";
import type { PanelView, TextView, ToolName, ToolView } from "../../infrastructure/text-logic/text-view.ts";

/** Buttons whose text is no name: signs, or shorter than what they do. */
const NAMED_BY_LABEL: ReadonlySet<ToolName> = new Set([
  "line",
  "numbers",
  "previous",
  "next",
  "matchCase",
  "close",
]);
const OPENS_PANEL: ReadonlySet<ToolName> = new Set(["find", "line"]);
const SWITCHES: ReadonlySet<ToolName> = new Set(["numbers", "wrap", "follow", "matchCase"]);

const BAR =
  "flex flex-wrap items-center gap-x-2 gap-y-1 border-b border-border bg-surface px-2 py-1 text-meta";

function Tool({ view, onTool }: { readonly view: ToolView; readonly onTool: (tool: ToolName) => void }) {
  const { tool, text, label, key, isOn } = view;
  return (
    <Button
      title={key === null ? label : `${label} (${key})`}
      {...(NAMED_BY_LABEL.has(tool) ? { "aria-label": label } : {})}
      {...(OPENS_PANEL.has(tool) ? { "aria-expanded": isOn } : {})}
      {...(SWITCHES.has(tool) ? { "aria-pressed": isOn } : {})}
      className={cn(isOn && "border-accent bg-selected-bg")}
      onClick={() => onTool(tool)}
    >
      {text}
    </Button>
  );
}

/** The line over the text: what the file is, where the reader is, and what can be done with it. */
export function TextToolbar({
  view: { status, place, note, tools },
  onTool,
}: {
  readonly view: Pick<TextView, "status" | "place" | "note" | "tools">;
  readonly onTool: (tool: ToolName) => void;
}) {
  return (
    <div className={cn(BAR, "text-muted-fg")}>
      <p role="status" aria-label="File" className="m-0 min-w-0">
        {status}
      </p>
      {place === "" ? null : (
        <p data-testid="text-place" className="m-0 min-w-0">
          {place}
        </p>
      )}
      {note === null ? null : (
        <p role="note" className="m-0 min-w-0 text-fg">
          {note.text}
        </p>
      )}
      {note?.isFailure === true ? <Button onClick={() => onTool("retry")}>Retry</Button> : null}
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
  view: { label, text, tools, outcome },
  isFieldUsed,
  onEdited,
  onTool,
  onFocus,
}: {
  readonly view: PanelView;
  readonly isFieldUsed: boolean;
  readonly onEdited: (text: string) => void;
  readonly onTool: (tool: ToolName) => void;
  readonly onFocus: () => void;
}) {
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (!isFieldUsed || field.current === null || field.current === field.current.ownerDocument.activeElement)
      return;
    field.current.focus();
    field.current.select();
  }, [isFieldUsed]);
  const isLine = label !== "Find";
  const before = tools.filter(({ tool }) => tool !== "stop" && tool !== "close");
  const after = tools.filter(({ tool }) => tool === "stop" || tool === "close");
  return (
    <section aria-label={label} className={BAR}>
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
        className={isLine ? "w-32" : "max-w-96 min-w-48 flex-1"}
        onFocus={onFocus}
        onChange={(event) => onEdited(event.target.value)}
      />
      {before.map((tool) => (
        <Tool key={tool.tool} view={tool} onTool={onTool} />
      ))}
      <span role="status" aria-label={label} className="min-w-0 flex-1 text-muted-fg">
        {outcome}
      </span>
      {after.map((tool) => (
        <Tool key={tool.tool} view={tool} onTool={onTool} />
      ))}
    </section>
  );
}
