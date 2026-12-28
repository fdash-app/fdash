import type { ScreenElementOf } from "@fdash-app/contracts";
import { useSyncExternalStore } from "react";
import { useTranslation } from "react-i18next";
import type { TextSession } from "../../features/text-viewer/text-session.ts";
import { useViewersView } from "../../features/viewers/viewers-context.ts";
import { sayWith } from "../text-viewer/said.ts";
import { type Drawn, useDrawing } from "./drawing.ts";

/** Where the user is in a text of the screen. It changes with every step of the scrolling, so it is not read out. */
export function ScreenTextPlace({ element: { view } }: Drawn<ScreenElementOf<"textPlace">>) {
  const { texts } = useDrawing();
  const session = useSyncExternalStore(texts.subscribe, () => texts.of(view));
  return session === undefined ? null : <PlaceIn session={session} />;
}

function PlaceIn({ session }: { readonly session: TextSession }) {
  const { t } = useTranslation();
  const { formats } = useViewersView();
  const { place } = useSyncExternalStore(session.subscribe, session.view).frame;
  return (
    <span data-testid="text-place" className="text-muted-fg">
      {place.map(sayWith(t, formats)).join(" · ")}
    </span>
  );
}
