import type { TextViewDto } from "@fdash-app/contracts";
import { useEffect, useState, useSyncExternalStore } from "react";
import { useTranslation } from "react-i18next";
import type { TextSession } from "../../features/text-viewer/text-session.ts";

/** Most texts are there before this; a word that comes and goes at once would only flicker. */
const SAID_AFTER_MS = 400;

/** Whether nothing of the text is seen yet, and it is on its way. */
export const isAwaited = ({ news, frame }: Pick<TextViewDto, "news" | "frame">): boolean =>
  news === null && frame.note?.isFailure !== true;

/** Says over the place of a text that is on its way, after a moment, that there is something to wait for. */
export function TextWaiting({ session }: { readonly session: TextSession | undefined }) {
  const isWaiting = useSyncExternalStore(
    session?.subscribe ?? hearNothing,
    () => session === undefined || isAwaited(session.view()),
  );
  return isWaiting ? <Waiting /> : null;
}

const hearNothing = () => () => undefined;

function Waiting() {
  const { t } = useTranslation();
  const [isLong, setLong] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setLong(true), SAID_AFTER_MS);
    return () => clearTimeout(timer);
  }, []);
  return (
    <p
      role="status"
      className="pointer-events-none absolute inset-0 m-0 grid place-content-center text-muted-fg"
    >
      {isLong ? t("panel.loading") : null}
    </p>
  );
}
