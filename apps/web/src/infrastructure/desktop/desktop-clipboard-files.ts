import {
  type DesktopClipboardAsk,
  DesktopClipboardReadSchema,
  DesktopClipboardWrittenSchema,
} from "@fdash-app/contracts";
import type { ClipboardFiles } from "@fdash-app/web-core";

type Ask = (asked: DesktopClipboardAsk) => Promise<unknown>;

/** The computer's clipboard through the desktop bridge; an answer that is none counts as a refusal. */
export function desktopClipboardFiles(ask: Ask): ClipboardFiles {
  const answerTo = (asked: DesktopClipboardAsk) => ask(asked).catch(() => null);
  const refused = { type: "problem", reason: "refused" } as const;
  return {
    async write(mode, sources) {
      const answer = DesktopClipboardWrittenSchema.safeParse(
        await answerTo({ type: "write", mode, sources: [...sources] }),
      );
      return answer.success ? answer.data : refused;
    },
    async read() {
      const answer = DesktopClipboardReadSchema.safeParse(await answerTo({ type: "read" }));
      return answer.success ? answer.data : refused;
    },
    async pasted(token, accepted) {
      await answerTo({ type: "pasted", token, accepted });
    },
  };
}
