/** Of a part that a bar may put into its menu. */
export interface InBarOptions {
  /**
   * `always`: it stays in sight in a bar without room for all, until nothing else helps. `never`: it is seldom wanted and stands in the menu, also where there
   * is room. Without it the last ones go first. The primary button goes last of all.
   */
  readonly inBar?: "always" | "never" | undefined;
}
