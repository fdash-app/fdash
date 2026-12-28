/** Of an action in a `ui.menu`. */
export interface ShowOptions {
  /**
   * `always`: it is always seen. `never`: it stands only behind the three dots. Without it, it is seen while there is room, and the last ones
   * go behind the dots first. It means nothing outside of a `ui.menu`.
   */
  readonly show?: "always" | "never" | undefined;
}
