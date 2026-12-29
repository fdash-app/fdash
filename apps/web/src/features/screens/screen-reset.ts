import type { BrowseContext, OpenScreens } from "@fdash-app/web-core";
import type { TFunction } from "i18next";
import type { PostMessage } from "../shell/use-status-messages.ts";

/** What takes the described screen of a tab back to how its plugin made it, and says why when that fails. */
export function screenReset(
  t: TFunction,
  open: Pick<OpenScreens, "resetOf">,
  post: PostMessage,
): NonNullable<BrowseContext["screenReset"]> {
  return (tabId) => {
    const reset = open.resetOf(tabId);
    if (reset === undefined) return undefined;
    return () => {
      void reset().then((problem) => {
        if (problem !== null) post(t("screens.resetFailed", { message: problem.message }), "error");
      });
    };
  };
}
