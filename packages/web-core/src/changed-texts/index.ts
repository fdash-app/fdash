/** Texts that are edited, over the changes that the core keeps (ADR-0061), without any drawing. */
export { ChangedText, type ChangedTextView } from "./changed-text.ts";
export { ChangedTexts, type TextToChange } from "./changed-texts.ts";
export type { TextFound } from "./find-in-text.ts";
export type {
  ChangedTextDeps,
  EditLogic,
  FileOnDisk,
  Letters,
  RescuedText,
  TextFiles,
  TextSelection,
  TextStage,
} from "./ports.ts";
export { viewOf } from "./ports.ts";
export type { NoticeAct, TextNotice } from "./text-notice.ts";
