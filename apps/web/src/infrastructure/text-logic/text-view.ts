/** What the shared text logic says is to be asked and drawn (`crates/text-web/src/view.rs`). */

export type ToolName =
  | "find"
  | "line"
  | "numbers"
  | "wrap"
  | "follow"
  | "retry"
  | "previous"
  | "next"
  | "matchCase"
  | "stop"
  | "go"
  | "close";

export interface ToolView {
  readonly tool: ToolName;
  readonly text: string;
  readonly label: string;
  readonly key: string | null;
  readonly isOn: boolean;
}

export interface PanelView {
  readonly label: string;
  readonly text: string;
  readonly tools: readonly ToolView[];
  readonly outcome: string;
}

export interface BarView {
  /** From 0 to 1. */
  readonly position: number;
  /** What the position is called while the thumb is held. */
  readonly label: string | null;
}

/** Two places in the loaded text: block, line and unit of the first, then of the one behind the last. */
export type Spots = readonly [number, number, number, number, number, number];

/** A loaded block: its id and how many lines of the file begin before it. */
export type LoadedBlock = readonly [id: number, before: number | null];

/** What is to be brought into view. */
export interface ShowView {
  readonly place: Spots | null;
  /** All of the place is to be seen sideways too. */
  readonly isAcross: boolean;
  /** At which part of the height of the view: 0 at its top, 1 at its bottom. */
  readonly fraction: number;
  /** It stays where it is when it is seen already. */
  readonly isSeenEnough: boolean;
}

export type TextOption = "wordWrap" | "lineNumbers";

export type TextAsk =
  | { readonly ask: "range"; readonly id: number; readonly from: number; readonly to: number }
  | { readonly ask: "token" }
  | {
      readonly ask: "scan";
      readonly id: number;
      readonly token: string;
      readonly route: "lines" | "matches";
      readonly query: Readonly<Record<string, string>>;
    }
  | { readonly ask: "cancel"; readonly id: number }
  | { readonly ask: "copy"; readonly text: string }
  | { readonly ask: "toggle"; readonly option: TextOption };

export interface TextView {
  readonly asks: readonly TextAsk[];
  /** When there is something to do without an answer or an act of the user. */
  readonly wake: number | null;
  /** The place that is kept with the tab. */
  readonly byte: number;
  readonly blocks: readonly LoadedBlock[];
  /** Whether the first loaded line is the first of the file. */
  readonly isBeginning: boolean;
  /** Said once. */
  readonly show: ShowView | null;
  readonly wordWrap: boolean;
  readonly numberColumns: number;
  readonly status: string;
  readonly place: string;
  readonly note: { readonly text: string; readonly isFailure: boolean } | null;
  readonly tools: readonly ToolView[];
  readonly panel: PanelView | null;
  /** The bar of a file that is not loaded whole. */
  readonly bar: BarView | null;
  readonly isFieldUsed: boolean;
  readonly selected: Spots | null;
  readonly current: Spots | null;
  readonly found: readonly (Spots | null)[];
}
