/** Described screens of plugins (ADR-0050): everything a user interface needs to draw one, without any drawing. */
export {
  type Area,
  type ArrangedScreen,
  areaOf,
  arranged,
  type Block,
  type BlocksPlace,
  blocksOf,
  fills,
  heightsIn,
  idsOfBlocks,
} from "./arrangement.ts";
export { type AskedPress, isAskedStill } from "./asked-press.ts";
export { BlockKeys } from "./block-keys.ts";
export type { CellEditor } from "./cell-edit.ts";
export { childrenOf, elementOf, type ScreenDescription } from "./description.ts";
export {
  cellKey,
  type Draft,
  type DraftProblem,
  type DraftValue,
  type ScreenCellPlace,
  textProblem,
} from "./drafts.ts";
export { EARLY_KEY_MS, isDangerous, isEarly, waitingAfter } from "./early-key.ts";
export { drawnName } from "./field-places.ts";
export {
  buttonOfEnter,
  type FrontRoom,
  frontOf,
  isFolded,
  isPressable,
  panelInFront,
  type ScreenFront,
} from "./front.ts";
export type { HandedOver, HandOver } from "./leaving.ts";
export {
  afterMove,
  type MovableBorder,
  type MovedBorders,
  movedWith,
  type Sizes,
  sizesWith,
} from "./movable-borders.ts";
export type { NotForgotten, ScreenNews, ScreenNotice } from "./notices.ts";
export { OpenScreens, type ScreenPreview, type ScreenTab } from "./open-screens.ts";
export { fitting } from "./room.ts";
export { ScreenClient } from "./screen-client.ts";
export type { ScreenClientDeps } from "./screen-client-deps.ts";
export type { ScreenHost } from "./screen-host.ts";
export type { ScreenPhase, ScreenSnapshot } from "./screen-phase.ts";
export { ScreenSession } from "./screen-session.ts";
export {
  actOf,
  type ByKey,
  type TextAnswer,
  type TextElement,
  type TextHand,
  type TextNews,
} from "./screen-texts.ts";
export type { ScreenView } from "./screen-view.ts";
export {
  repeatsHeld,
  type ShortcutAct,
  type ShortcutPlace,
  shortcutAct,
  shortcutKeys,
  shortcutOf,
  shortcutOfEnter,
} from "./shortcuts.ts";
export { type ScreenRoom, type StandingScreen, standing } from "./standing.ts";
export { type KeyTaken, type TableAround, TableHands } from "./table-hands.ts";
export {
  afterEdit,
  type TablePress,
  type TableShape,
  type TableStep,
  tableStep,
} from "./table-keys.ts";
export { type ColumnAway, isFitColumn, type TableRoom, tableRoom } from "./table-room.ts";
export { pastedCells, type RowClick, rowClick } from "./table-selection.ts";
export type { TableView } from "./table-view.ts";
export { type UsefulActs, usefulActs, withTextActs } from "./text-acts.ts";
export { type TextMeaning, textMeaning } from "./text-meaning.ts";
export type { TypedAt } from "./typed-ahead.ts";
export type { UserAction } from "./user-action.ts";
