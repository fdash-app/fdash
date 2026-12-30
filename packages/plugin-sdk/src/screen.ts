/**
 * Screens that fdash draws from a description (ADR-0050), so that they need no web page. A plugin's server entry gives
 * them to `definePlugin({ screens })`; their code runs there.
 */
export type {
  FrameJob,
  ScreenIcon,
  ScreenTextCounting,
  ScreenTextEncoding,
  ScreenTextLine,
  ScreenTextRange,
  ScreenTextSearch,
} from "@fdash-app/contracts";
export type { AnyTextView } from "./screen/any-text-view.ts";
export type {
  AreaOptions,
  BarPart,
  DetailsOptions,
  LinePart,
  RowPart,
  SplitterOptions,
} from "./screen/areas.ts";
export type { ButtonOptions, ButtonPart } from "./screen/button.ts";
export { type ScreenDefinition, screen, viewerScreen } from "./screen/define-screen.ts";
export { encodingName, encodings } from "./screen/encodings.ts";
export type { ChoiceOptions, FieldOptions, RepeatedFieldOptions, TextFieldOptions } from "./screen/fields.ts";
export type { FilterChoice } from "./screen/filter.ts";
export type { MenuOptions, MenuPart } from "./screen/menu.ts";
export type { OpenScreenFile } from "./screen/open-files.ts";
export type { Part, Parts, ShortcutHandler, ShortcutOptions } from "./screen/part.ts";
export type {
  PlanState,
  ScreenContext,
  ScreenItem,
  ScreenKv,
  View,
  ViewWithShortcuts,
} from "./screen/screen.ts";
export type { ScreenTask } from "./screen/screen-tasks.ts";
export { type AnyState, type NeedsValue, type State, state, type Valued } from "./screen/state.ts";
export type {
  Cell,
  Column,
  EmptyTable,
  NumberColumn,
  RequiredNumberColumn,
  RowGroup,
  Rows,
  TableOptions,
  TextColumn,
} from "./screen/table-options.ts";
export { type TextEdit, type TextEditState, textEdit } from "./screen/text-edit.ts";
export type { TextEditOptions } from "./screen/text-edit-part.ts";
export { type TextView, textView } from "./screen/text-view.ts";
export type { TextViewOptions } from "./screen/text-view-part.ts";
export { type Card, type Fact, type Snippet, ui } from "./screen/ui.ts";
export type { Around, FileSteps, Neighbour, ViewerScreenContext } from "./screen/viewer-screen.ts";
export { fileKey } from "./task-path.ts";
