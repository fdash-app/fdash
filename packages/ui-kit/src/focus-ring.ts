/**
 * The keyboard focus marks of ui-kit (WCAG 2.4.7, owner decision 2027-01-01: quiet, one pixel). The
 * colours are 3:1 on what they stand on (`theme-tokens.test.ts`). Forced colours (Windows high
 * contrast) remove a ring, which is a box-shadow; `outline-hidden` keeps a transparent outline there
 * that the system paints instead. A focusable ui-kit element that hides the browser's outline uses one
 * of these (`styling.test.ts`).
 */

/** A control: a 1 px ring in `--fd-focus-ring` on its edge. */
export const FOCUS_RING =
  "outline-none focus-visible:outline-hidden focus-visible:ring-1 focus-visible:ring-focus-ring";

/** Beside {@link FOCUS_RING} on a control filled with the accent or danger colour: a gap, or the ring would vanish. */
export const FOCUS_RING_GAP = "focus-visible:ring-offset-1 focus-visible:ring-offset-surface";

/**
 * A text field or a list of choices: its own 1 px border turns to the ring's colour, nothing moves. An invalid
 * field keeps the danger border and gets a second pixel of it.
 */
export const FOCUS_BORDER =
  "outline-none focus-visible:outline-hidden focus-visible:border-focus-ring aria-invalid:focus-visible:border-danger aria-invalid:focus-visible:ring-1 aria-invalid:focus-visible:ring-danger";

/**
 * An item of a menu: beside the highlighted background a thin outline inside it in a calm colour, as native
 * menus draw under the keyboard. With a mouse the background alone (`:focus-visible`).
 */
export const FOCUS_MENU_ITEM =
  "outline-none focus-visible:outline-1 focus-visible:outline-solid focus-visible:-outline-offset-1 focus-visible:outline-menu-focus forced-colors:focus-visible:outline-2";

/** Beside {@link FOCUS_MENU_ITEM} on an item filled with the accent: the outline inside the fill, in its text colour. */
export const FOCUS_MENU_ITEM_ON_FILL = "focus-visible:outline-accent-fg focus-visible:-outline-offset-2";

/**
 * The ring drawn inside the control, for a control its host clips (a tab, an embedded button, a
 * job tile's parts): in forced colours an outline inside the edge.
 */
export const FOCUS_RING_INSET =
  "outline-none focus-visible:ring-1 focus-visible:ring-inset focus-visible:ring-focus-ring forced-colors:focus-visible:outline-2 forced-colors:focus-visible:outline-solid forced-colors:focus-visible:-outline-offset-2";

/**
 * The ring of a focusable element that draws its own outline as its edge (a jobs list row, whose
 * tile outline is its border): the ring inside it, the outline left alone; in forced colours the
 * outline grows thicker while focused.
 */
export const FOCUS_RING_OUTLINED =
  "focus-visible:ring-1 focus-visible:ring-inset focus-visible:ring-focus-ring forced-colors:focus-visible:outline-3";

/** For a line that clips what sticks out of it and is no higher than its controls: the rings of all of them are drawn inside. */
export const FOCUS_RINGS_INSIDE = "[&_:focus-visible]:ring-inset [&_:focus-visible]:ring-offset-0";
