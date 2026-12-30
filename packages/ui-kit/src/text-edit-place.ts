/** Where a letter of a text area stands, which the browser does not say: a copy of the text with the same rows is asked. */

/** What makes the rows of the text area, which the copy has to have too. */
export const EDIT_ROWS = "m-0 p-2 font-mono text-field leading-snug [tab-size:4]";
export const editWrap = (wrap: boolean) => (wrap ? "whitespace-pre-wrap wrap-anywhere" : "whitespace-pre");

interface LetterPlace {
  /** In pixels from the first row and the first column of the text. */
  readonly top: number;
  readonly left: number;
  readonly height: number;
}

export function placeOfLetter(area: HTMLTextAreaElement, offset: number): LetterPlace {
  const text = area.value;
  const isWrapped = area.wrap !== "off";
  const lineStart = text.lastIndexOf("\n", offset - 1) + 1;
  // Without wrap every line is one row, so the line of the letter is enough.
  const from = isWrapped ? 0 : lineStart;
  const end = text.indexOf("\n", offset);
  const copy = area.ownerDocument.createElement("div");
  copy.ariaHidden = "true";
  copy.className = `invisible absolute top-0 left-0 box-border w-(--width) ${EDIT_ROWS} ${editWrap(isWrapped)}`;
  copy.style.setProperty("--width", `${area.clientWidth}px`);
  const letter = area.ownerDocument.createElement("span");
  // Never empty, so that it has a place also at the end of a line.
  letter.textContent = `${text.slice(offset, end === -1 ? text.length : end)}\u200b`;
  copy.append(text.slice(from, offset), letter);
  // Not into the document flow of who uses the area, but where it has the same font and size.
  area.after(copy);
  const [box, own] = [letter.getClientRects()[0], copy.getBoundingClientRect()];
  copy.remove();
  if (box === undefined) return { top: 0, left: 0, height: 0 };
  const row =
    Number.parseFloat(area.ownerDocument.defaultView?.getComputedStyle(area).lineHeight ?? "0") || 0;
  let rows = 0;
  if (!isWrapped)
    for (let at = text.indexOf("\n"); at !== -1 && at < lineStart; at = text.indexOf("\n", at + 1)) rows++;
  return { top: box.top - own.top + rows * row, left: box.left - own.left, height: box.height };
}

/** How far a letter stays from the edges of the view, in rows. */
const MARGIN_ROWS = 1;

/** Scrolls to a letter that is out of sight, into the upper part of the view, as what follows it matters more. */
export function scrollToLetter(area: HTMLTextAreaElement, offset: number): void {
  const { top, left, height } = placeOfLetter(area, offset);
  const margin = MARGIN_ROWS * height;
  const [above, below] = [area.scrollTop + margin, area.scrollTop + area.clientHeight - margin - height];
  if (top < above || top > below) area.scrollTop = top - area.clientHeight / 3;
  const [before, after] = [area.scrollLeft + margin, area.scrollLeft + area.clientWidth - margin];
  if (left < before || left > after) area.scrollLeft = left - area.clientWidth / 3;
}
