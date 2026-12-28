import { type AskedPress, isAskedStill, type ScreenSession } from "@fdash-app/web-core";
import { useEffect, useState } from "react";
import type { Press } from "./drawing.ts";

type Asked = AskedPress & { readonly press: Press };

/**
 * The question before a press that wants one. It is over when the button is not the one the user was asked about any more, and
 * then the user is told so (`dropped`), as they may have said yes in their mind already.
 */
export function useQuestion(session: () => ScreenSession | undefined) {
  const [asked, setAsked] = useState<Asked | null>(null);
  const [dropped, setDropped] = useState<Press | null>(null);
  const isOver = asked !== null && !isAskedStill(asked, session());
  const drop = (press: Press) => {
    setAsked(null);
    setDropped(press);
  };
  useEffect(() => {
    if (asked !== null && isOver) drop(asked.press);
  });
  return {
    asked: asked === null || isOver ? null : asked.press,
    dropped,
    ask: (press: Press) => {
      const now = session();
      if (now === undefined) return;
      const { id, row, action, button } = press;
      setDropped(null);
      setAsked({
        press,
        place: { id, row, action },
        button,
        session: now,
        seen: now.view.screen.version,
      });
    },
    /** The user said yes. Answers the drawing they said it to, when it is still for the same thing. */
    confirm: (): { readonly press: Press; readonly seen: number } | undefined => {
      const now = session();
      if (asked === null || now === undefined) return undefined;
      if (!isAskedStill(asked, now)) {
        drop(asked.press);
        return undefined;
      }
      setAsked(null);
      return { press: asked.press, seen: asked.seen };
    },
    close: () => setAsked(null),
    forgetDropped: () => setDropped(null),
  };
}
