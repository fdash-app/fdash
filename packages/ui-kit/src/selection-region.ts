import { useEffect } from "react";
import { cn } from "./cn.ts";

/**
 * Marks a region that text is selected in as in a page of its own: while it was pressed or got the focus last, nothing around it can
 * be selected, so "Select all" of the browser and a drag beyond its edge stay in it. Spread it on the element.
 */
export const SELECTION_REGION = { "data-selection-region": "" } as const;

const REGION = "[data-selection-region]";
/** On the region that is selected in now, and on the root while there is one. */
const [CURRENT, HAS_CURRENT] = ["data-selecting", "data-has-selecting"];
/**
 * The value of `CURRENT` while the browser takes the region for something the user writes in. That is the one thing a selection never
 * leaves: "Select all" begins and ends in it, and the handle of a phone that is dragged beyond its edge scrolls it line by line.
 */
const ENCLOSED = "enclosed";
/** So long a handle rests before the region is one to read again; an end that was lost comes back later, as that ends the dragging. */
const [REST_MS, LOST_MS] = [500, 1000];

/**
 * For the root: only what is in the current region can be selected. A text field keeps its own selection. No rule is for every element:
 * the browser would compute all of them again each time, also each line of a text area, which takes seconds for a long text.
 */
export const ONLY_IN_REGION = cn(
  "data-has-selecting:select-none",
  "data-has-selecting:[&_.select-text:where(:not([data-selecting],input))]:select-none",
  "data-has-selecting:[&_[data-selecting]]:select-text",
  "data-has-selecting:[&_[data-selecting]_.select-text]:select-text",
  "data-has-selecting:[&_[data-selecting=enclosed]]:[-webkit-user-modify:read-write-plaintext-only]",
);

/** The ends of the selection that fdash itself set in a page last. */
const setHere = new WeakMap<Document, Ends>();

/** Pages where the browser took a wrong place for an end while a handle is dragged, with the right one. */
const lostEnds = new WeakMap<Document, Place>();

/** Looks at the selection of a page: the browser tells of a change only later, and others may read it before. */
const lookers = new WeakMap<Document, () => void>();

/** Whether the selection of a page has a wrong end for now: what is told of it waits, and nothing else is selected. */
export function isEndLost(page: Document): boolean {
  lookers.get(page)?.();
  return lostEnds.has(page);
}

const isAt = (one: Ends | undefined, other: Ends | undefined) =>
  one?.every(({ node, offset }, end) => node === other?.[end]?.node && offset === other[end].offset) === true;

/**
 * Selects from one place to another as the user would, but for the handles; any selection fdash sets in a region goes through here.
 * A handle or a mouse that is still dragged goes on moving the end `to`, which may be before the other one.
 */
export function selectBetween(selection: Selection, from: Place, to: Place): void {
  selection.setBaseAndExtent(from.node, from.offset, to.node, to.offset);
  // As the browser names them.
  if (from.node.ownerDocument !== null) setHere.set(from.node.ownerDocument, endsOf(selection.getRangeAt(0)));
}

const isField = (target: EventTarget | null) =>
  target instanceof Element && target.matches("input, textarea");

export interface Place {
  readonly node: Node;
  readonly offset: number;
}
type Ends = readonly [Place, Place];

const endsOf = ({ startContainer, startOffset, endContainer, endOffset }: Range): Ends => [
  { node: startContainer, offset: startOffset },
  { node: endContainer, offset: endOffset },
];

function rangeOf(from: Place, to: Place): Range {
  const range = new Range();
  range.setStart(from.node, from.offset);
  range.setEnd(to.node, to.offset);
  // An end before the start takes the start with it.
  if (range.startContainer !== from.node || range.startOffset !== from.offset)
    range.setEnd(from.node, from.offset);
  return range;
}

/** The browser may name a place in another way, such as the end of a line for the beginning of the next. */
const isSame = (one: Place, other: Place) => rangeOf(one, other).toString().trim() === "";

/** By how many lines a place is not seen in the region with a line to spare: above 0 it is at the edge, from 2 on wholly outside, also at a side. */
function hidden(region: Element, { node, offset }: Place): number {
  const letter = rangeOf({ node, offset }, { node, offset }).getBoundingClientRect();
  // An empty line has no letter.
  const line = node instanceof Element ? node : node.parentElement;
  const { top, bottom, height } = letter.height > 0 || line === null ? letter : line.getBoundingClientRect();
  const box = region.getBoundingClientRect();
  // In a long line; an empty one is as wide as the text and never out at a side.
  if (letter.height > 0 && (letter.right < box.left || letter.left > box.right)) return 2;
  return height === 0 ? 0 : 1 + Math.max(box.top - top, bottom - box.bottom) / height;
}

/** Follows which region is selected in, for the whole document. */
export function useSelectionRegion(root: HTMLElement | null): void {
  useEffect(() => {
    if (root === null) return undefined;
    const page = root.ownerDocument;
    const ended = new AbortController();
    const { signal } = ended;
    let current: HTMLElement | null = null;
    let isTouch = false;
    let isPressed = false;
    /** Something is selected, so the selection that comes next can be one whose handle is dragged. */
    let isSelected = false;
    /** A new selection begins, as by a long press, which no handle does. */
    let isBegun = false;
    let ends: Ends | undefined;
    let rest: ReturnType<typeof setTimeout> | undefined;

    const enclose = (region: HTMLElement) => {
      region.setAttribute(CURRENT, ENCLOSED);
      // No keyboard comes up for it.
      region.setAttribute("inputmode", "none");
      region.setAttribute("spellcheck", "false");
    };
    const open = () => {
      clearTimeout(rest);
      if (current?.getAttribute(CURRENT) !== ENCLOSED) return;
      current.setAttribute(CURRENT, "");
      current.removeAttribute("inputmode");
      current.removeAttribute("spellcheck");
    };
    const isOutOfSight = () => {
      const region = current;
      return (
        region !== null && ends?.some((end) => region.contains(end.node) && hidden(region, end) > 0) === true
      );
    };
    /** The user takes no handle now: the region stays enclosed only while an end is out of sight or at the edge. */
    const rested = () => {
      isBegun = false;
      const selection = page.getSelection();
      if (current === null || selection === null || !isSelected || !isTouch || isPressed) return;
      const { focusNode, focusOffset } = selection;
      const lost = lostEnds.get(page);
      lostEnds.delete(page);
      if (lost !== undefined && focusNode !== null) {
        // Rather nothing than a part, when its line is gone.
        if (!lost.node.isConnected) {
          selection.removeAllRanges();
          return;
        }
        selectBetween(selection, lost, { node: focusNode, offset: focusOffset });
        ends = endsOf(selection.getRangeAt(0));
      }
      if (isOutOfSight()) enclose(current);
      else open();
    };
    const restIn = (ms: number) => {
      clearTimeout(rest);
      rest = setTimeout(rested, ms);
    };
    /** Before anything uses the selection. */
    const putBack = () => {
      if (isEndLost(page)) rested();
    };
    const settle = () => {
      putBack();
      open();
    };
    const leave = () => {
      settle();
      lostEnds.delete(page);
      current?.removeAttribute(CURRENT);
      root.removeAttribute(HAS_CURRENT);
      current = null;
    };
    const follow = ({ target }: Event) => {
      const region = target instanceof HTMLElement ? target.closest<HTMLElement>(REGION) : null;
      if (region === current) return;
      leave();
      if (region === null) return;
      region.setAttribute(CURRENT, "");
      root.setAttribute(HAS_CURRENT, "");
      current = region;
    };
    const pressed = (event: PointerEvent) => {
      settle();
      isPressed = true;
      isTouch = event.pointerType !== "mouse";
      follow(event);
    };
    const released = ({ type }: Event) => {
      isPressed = false;
      // The browser scrolls from here on. After a tap it may take the selection away first.
      if (type === "pointercancel") rested();
      else restIn(REST_MS);
    };
    const scrolled = () => {
      if (!isTouch || isPressed || isEndLost(page) || current === null || !isSelected) return;
      // A handle that scrolls tells of its new place only after it: whether the region is to be read again shows later.
      if (isOutOfSight()) enclose(current);
      restIn(REST_MS);
    };

    /** "Select all" of the browser begins at the page and would keep its ends there, where a phone then shows its handles. */
    const selecting = (event: Event) => {
      isBegun = true;
      if (event.target !== page.body || current === null) return;
      enclose(current);
      // Not every browser knows the style.
      if (getComputedStyle(current).getPropertyValue("-webkit-user-modify").startsWith("read-write")) {
        event.preventDefault();
        // Its command and not a script's selection, which a phone shows no handles and no menu for.
        page.execCommand("selectAll");
      }
      open();
    };

    /**
     * The browser tells nothing of a handle but that the selection is another one while no finger is on the page. When one is taken
     * it sets the other end anew, by where that is on the screen: it needs the region enclosed for an end out of sight, and has no
     * place at all for one so far away that it is not painted.
     */
    const selected = () => {
      const selection = page.getSelection();
      const now =
        selection === null || selection.isCollapsed || current?.contains(selection.focusNode) !== true
          ? undefined
          : endsOf(selection.getRangeAt(0));
      const ours = setHere.get(page);
      setHere.delete(page);
      const [before, isNew] = [ends, isBegun || !isSelected];
      isBegun = false;
      // It was looked at before the browser told of it, or a tap only shows its handles again.
      if (isAt(now, before)) return;
      [ends, isSelected] = [now, selection?.isCollapsed === false];
      if (isNew || now === undefined) lostEnds.delete(page);
      if (selection === null || current === null || now === undefined) {
        open();
        return;
      }
      if (isAt(ours, now) || isNew || !isTouch || isPressed) return;
      const { anchorNode: node, anchorOffset: offset } = selection;
      const region = current;
      if (
        !lostEnds.has(page) &&
        node !== null &&
        before?.every((end) => !isSame(end, { node, offset })) === true
      ) {
        const [one, other] = before;
        const far = hidden(region, one) > hidden(region, other) ? one : other;
        // An end in sight was moved by the browser on purpose, as when it takes more than a word.
        if (hidden(region, far) >= 2) lostEnds.set(page, far);
      }
      enclose(region);
      restIn(lostEnds.has(page) ? LOST_MS : REST_MS);
    };

    const isEnclosed = () => current?.getAttribute(CURRENT) === ENCLOSED;
    /** Nothing is written into the region. The browser may name any element in it, such as the line where the selection begins. */
    const written = (event: Event) => {
      if (isEnclosed() && !isField(event.target)) event.preventDefault();
    };
    const cut = (event: Event) => {
      if (!isEnclosed() || isField(event.target)) return;
      event.preventDefault();
      page.execCommand("copy");
    };

    lookers.set(page, selected);
    const early = { capture: true, signal };
    page.addEventListener("pointerdown", pressed, early);
    for (const type of ["pointerup", "pointercancel"]) page.addEventListener(type, released, early);
    page.addEventListener("scroll", scrolled, { ...early, passive: true });
    page.addEventListener("focusin", follow, early);
    page.addEventListener("keydown", settle, early);
    page.addEventListener("selectstart", selecting, early);
    page.addEventListener("selectionchange", selected, early);
    for (const type of ["beforeinput", "drop"]) page.addEventListener(type, written, early);
    // The menu of a phone copies without any press.
    page.addEventListener("copy", putBack, early);
    page.addEventListener("cut", cut, early);
    return () => {
      leave();
      lookers.delete(page);
      ended.abort();
    };
  }, [root]);
}
