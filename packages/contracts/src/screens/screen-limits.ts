/**
 * The limits of described screens (ADR-0050). A description comes from plugin code, which may be broken or hostile, so
 * nobody who reads one works without a bound.
 */
export const SCREEN_LIMITS = {
  /** One update, and one set of messages, as JSON text in UTF-8. */
  updateBytes: 512 * 1024,
  messageBytes: 4 * 1024 * 1024,
  /** Elements of a whole screen. */
  elements: 2_000,
  /** Elements inside each other. */
  depth: 12,
  /** Children of one element, options of a select, items of cards, facts and snippets. */
  items: 1_000,
  /** Choices of a filter, which all show. */
  choices: 7,
  /** Rows of a table that are described at a time; the table itself may have {@link SCREEN_LIMITS.rowCount}. */
  rowsAtOnce: 400,
  rowCount: 1_000_000,
  columns: 24,
  /** Rows that one paste writes into. */
  pastedRows: 2_000,
  /** Files that a screen watches for changes. */
  watchedFiles: 32,
  /**
   * Files before the one that a viewer shows, and as many after it, that its screen knows without asking: more than anybody presses
   * a key while one file opens, so that no press is lost.
   */
  neighbours: 50,
  /** A label, a title, a cell. */
  label: 1_000,
  /** A key that the plugin gives: it may be a path. */
  key: 8_000,
  /** The value of a field, a long text. */
  text: 20_000,
  /** A text of the plugin's own that is shown as a file is, in UTF-8. */
  ownTextBytes: 256 * 1024,
  /** What `breakLinesAfter` of a text may be, in bytes. */
  brokenLineLeast: 1024,
  brokenLineMost: 16 * 1024,
} as const;
