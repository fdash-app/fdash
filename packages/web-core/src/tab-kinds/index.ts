/** Tab kinds: what a tab can show, one folder per kind (ADR-0038). */
export { HISTORY_LIMIT } from "./folder/index.ts";
export { HEADER_COMMANDS } from "./header-commands.ts";
export type { OpenBesideContext } from "./open-beside.ts";
export * from "./page/index.ts";
export { type SteppedList, steppedList } from "./stepped-list.ts";
export type { LeftText } from "./stored-text-places.ts";
export type { KindTab, TabIcon, TabNames } from "./tab-kind.ts";
export { isDetachable, keysOfWaitingTab, openerOf, tabIcon, tabIconSvg, tabKeys } from "./tab-questions.ts";
export { type OfferedScreens, saveScreenState, screenOpening, tabScreen } from "./tab-screen.ts";
export { duplicatedKind, fileLeftIn, keepTextPlace, textFileIn, textPlaceIn } from "./text-places.ts";
export * from "./viewer/index.ts";
