/** Which place in the text is meant by a point beside it, in the direction the text is read. */

interface Box {
  readonly left: number;
  readonly right: number;
  readonly top: number;
  readonly bottom: number;
}

/** A piece of text as it is seen. */
export interface SeenPiece extends Box {
  /** How far it is turned to the right, in degrees; the text of a page that lies on its side by 90. */
  readonly turn: number;
  /** Read from right to left. */
  readonly isRtl: boolean;
}

export interface PlaceBeside {
  /** The piece of text, by its number in reading order. */
  readonly index: number;
  /** Behind it, not before it. */
  readonly isAfter: boolean;
}

/** In the line at that height the end of the nearest piece; between lines the beginning of the one below. */
export function placeBeside(pieces: readonly SeenPiece[], x: number, y: number): PlaceBeside | undefined {
  const turn = turnAt(pieces, x, y);
  if (turn === undefined) return undefined;
  const point = upright({ left: x, right: x, top: y, bottom: y }, turn);
  let nearest: (PlaceBeside & { readonly far: number }) | undefined;
  let below: { readonly index: number; readonly top: number } | undefined;
  let last: number | undefined;
  for (const [index, piece] of pieces.entries()) {
    if (quarter(piece.turn) !== turn) continue;
    last = index;
    const { left, right, top, bottom } = upright(piece, turn);
    if (top > point.top) {
      if (below === undefined || top < below.top) below = { index, top };
      continue;
    }
    if (bottom < point.top) continue;
    const far = Math.max(left - point.left, point.left - right, 0);
    if (nearest !== undefined && far >= nearest.far) continue;
    nearest = { index, isAfter: piece.isRtl ? point.left < left : point.left > right, far };
  }
  if (nearest !== undefined) return { index: nearest.index, isAfter: nearest.isAfter };
  if (below !== undefined) return { index: below.index, isAfter: false };
  return last === undefined ? undefined : { index: last, isAfter: true };
}

/** The turn of the piece nearest to a point; none for text that stands aslant. */
function turnAt(pieces: readonly SeenPiece[], x: number, y: number): number | undefined {
  let nearest: { readonly turn: number | undefined; readonly far: number } | undefined;
  for (const { left, right, top, bottom, turn } of pieces) {
    const far = Math.hypot(Math.max(left - x, x - right, 0), Math.max(top - y, y - bottom, 0));
    if (nearest === undefined || far < nearest.far) nearest = { turn: quarter(turn), far };
  }
  return nearest?.turn;
}

/** 0, 90, 180 or 270. */
function quarter(turn: number): number | undefined {
  const nearest = Math.round(turn / 90) * 90;
  return Math.abs(turn - nearest) > 1 ? undefined : ((nearest % 360) + 360) % 360;
}

/** A box turned back, so that its text is read to the right and its lines go down. */
function upright(box: Box, turn: number): Box {
  const { left, right, top, bottom } = box;
  if (turn === 90) return { left: top, right: bottom, top: -right, bottom: -left };
  if (turn === 180) return { left: -right, right: -left, top: -bottom, bottom: -top };
  if (turn === 270) return { left: -bottom, right: -top, top: left, bottom: right };
  return box;
}
