import type { useViewerQuestion } from "../features/viewers/use-viewer-question.ts";
import { OpenWithDialog } from "./open-with-dialog.tsx";

/** The "Open with…" question while it waits. */
export function OpenWithQuestion({
  viewers,
}: {
  readonly viewers: Pick<
    ReturnType<typeof useViewerQuestion>,
    "question" | "choose" | "download" | "dismissQuestion"
  >;
}) {
  const { question, choose, download, dismissQuestion } = viewers;
  if (question === null) return null;
  return (
    <OpenWithDialog question={question} onChoose={choose} onDownload={download} onClose={dismissQuestion} />
  );
}
