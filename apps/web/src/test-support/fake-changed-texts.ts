import { ChangedTexts, type CoreClient } from "@fdash-app/web-core";
import type { ChangedTextsView } from "../features/changed-texts/use-changed-texts.ts";

/** The texts of a window that edits none, or those over the client of a test. */
export function fakeChangedTexts(client?: Pick<CoreClient, "subscribe">): ChangedTextsView {
  let views = 0;
  return {
    texts: new ChangedTexts({
      client: {
        subscribe: (listener) => client?.subscribe(listener) ?? (() => undefined),
        reportChangedFilesInUse: () => undefined,
      },
      unsaved: { tell: () => undefined },
      hasTab: () => true,
    }),
    newView: () => {
      views += 1;
      return `view-${views}`;
    },
    preview: () => true,
  };
}
