import type { ScreenElementOf } from "@fdash-app/contracts";
import { cn } from "@fdash-app/ui-kit";
import type { ChangedText } from "@fdash-app/web-core";
import { useSyncExternalStore } from "react";
import { useTranslation } from "react-i18next";
import type { TextSession } from "../../features/text-viewer/text-session.ts";
import { useViewersView } from "../../features/viewers/viewers-context.ts";
import { sayWith } from "../text-viewer/said.ts";
import { type Drawn, useDrawing } from "./drawing.ts";

/** Where the user is in a text of the screen. It changes with every step of the scrolling, so it is not read out. */
export function ScreenTextPlace({
  element: { view },
  isInTone = false,
}: Drawn<ScreenElementOf<"textPlace">> & {
  /** The line or bar around it has a tone, which it takes. */
  readonly isInTone?: boolean;
}) {
  const { texts } = useDrawing();
  const text = useSyncExternalStore(texts.subscribe, () => texts.of(view));
  if (text === undefined) return null;
  return "read" in text ? (
    <PlaceIn session={text.read.session} isInTone={isInTone} />
  ) : (
    <CursorIn text={text.edited} isInTone={isInTone} />
  );
}

/** Where the cursor is in a text that is edited. */
function CursorIn({ text, isInTone }: { readonly text: ChangedText; readonly isInTone: boolean }) {
  const { t } = useTranslation();
  const { formats } = useViewersView();
  const { news } = useSyncExternalStore(text.subscribe, text.view);
  if (news === undefined || !("line" in news)) return null;
  const at = { line: formats.count(news.line), column: formats.count(news.column) };
  return <Place isInTone={isInTone} text={t("textEdit.place", at)} />;
}

const Place = ({ text, isInTone }: { readonly text: string; readonly isInTone: boolean }) => (
  <span data-testid="text-place" className={cn(!isInTone && "text-muted-fg")}>
    {text}
  </span>
);

function PlaceIn({ session, isInTone }: { readonly session: TextSession; readonly isInTone: boolean }) {
  const { t } = useTranslation();
  const { formats } = useViewersView();
  const { place } = useSyncExternalStore(session.subscribe, session.view).frame;
  return <Place isInTone={isInTone} text={place.map(sayWith(t, formats)).join(" · ")} />;
}
