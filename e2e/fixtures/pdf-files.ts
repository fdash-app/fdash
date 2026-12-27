import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { WORK_ROOT } from "./work-root.ts";

/** PDF documents made here, so the repository holds no binary fixtures. */

/** A page: its lines from the top down, its size in points and how it is turned. */
export interface PdfPage {
  readonly lines: readonly string[];
  readonly width?: number;
  readonly height?: number;
  readonly rotate?: 0 | 90 | 180 | 270;
  /** Not a page at all, as in a file that lost a part. */
  readonly isDamaged?: boolean;
  /** Bytes before what is drawn, for a file that is read in parts. */
  readonly padding?: number;
}

const WIDTH = 420;
const HEIGHT = 595;
/** Where the first line stands, from the left and from the top. */
const LEFT = 40;
const TOP = 95;

/** Helvetica in the encoding of Windows, which has the letters of western Europe. */
const FONT = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>";

interface Look {
  readonly fontSize?: number;
  readonly leading?: number;
  /** Letters that stand for others, such as Hebrew ones, which Helvetica does not have. */
  readonly letters?: Readonly<Record<string, string>>;
}

/** A PDF with lines of Helvetica text on its pages (A5 by default), with a correct cross-reference table. */
export function pdf(
  pages: readonly PdfPage[],
  { fontSize = 18, leading = 24, letters = {} }: Look = {},
): Buffer {
  const objects: string[] = [];
  const pageIds = pages.map((_, index) => 4 + index * 2);
  objects[1] = "<< /Type /Catalog /Pages 2 0 R >>";
  objects[2] = `<< /Type /Pages /Kids [${pageIds.map((id) => `${String(id)} 0 R`).join(" ")}] /Count ${String(pages.length)} >>`;
  // After the pages.
  const lettersId = 4 + pages.length * 2;
  objects[3] = FONT.replace(" >>", ` /ToUnicode ${String(lettersId)} 0 R >>`);
  pages.forEach(
    ({ lines, width = WIDTH, height = HEIGHT, rotate = 0, isDamaged = false, padding = 0 }, index) => {
      const id = pageIds[index] ?? 0;
      const shown = lines.map((line) => `(${line.replace(/[\\()]/g, "\\$&")}) Tj T*`).join("\n");
      // A square in place of a text, as in a scanned page.
      const drawn = lines.length === 0 ? "40 400 100 100 re f" : "";
      const stream = `${padding === 0 ? "" : `${"%".padEnd(padding, "z")}\n`}${drawn}\nBT /F1 ${String(fontSize)} Tf ${String(leading)} TL ${String(LEFT)} ${String(height - TOP)} Td\n${shown}\nET`;
      objects[id] = isDamaged
        ? "(lost)"
        : `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 ${String(width)} ${String(height)}] /Rotate ${String(rotate)} /Resources << /Font << /F1 3 0 R >> >> /Contents ${String(id + 1)} 0 R >>`;
      objects[id + 1] = `<< /Length ${String(stream.length)} >>\nstream\n${stream}\nendstream`;
    },
  );
  const map = lettersMap(letters);
  objects[lettersId] = `<< /Length ${String(map.length)} >>\nstream\n${map}\nendstream`;
  const parts = ["%PDF-1.4\n"];
  const offsets: number[] = [];
  let length = parts[0]?.length ?? 0;
  const add = (part: string) => {
    parts.push(part);
    length += part.length;
  };
  for (let id = 1; id < objects.length; id += 1) {
    offsets[id] = length;
    add(`${String(id)} 0 obj\n${objects[id] ?? ""}\nendobj\n`);
  }
  const xref = length;
  add(`xref\n0 ${String(objects.length)}\n0000000000 65535 f \n`);
  for (let id = 1; id < objects.length; id += 1) {
    add(`${String(offsets[id] ?? 0).padStart(10, "0")} 00000 n \n`);
  }
  add(`trailer\n<< /Size ${String(objects.length)} /Root 1 0 R >>\nstartxref\n${String(xref)}\n%%EOF\n`);
  // Every character is one byte.
  return Buffer.from(parts.join(""), "latin1");
}

/** What the letters of the font mean (PDF 32000-1, 9.10.3); the others mean themselves. */
function lettersMap(letters: Readonly<Record<string, string>>): string {
  const hex = (text: string, digits: number) =>
    [...text].map((sign) => (sign.codePointAt(0) ?? 0).toString(16).padStart(digits, "0")).join("");
  const pairs = Object.entries(letters).map(([from, to]) => `<${hex(from, 2)}> <${hex(to, 4)}>`);
  const ranges = "1 begincodespacerange <00> <FF> endcodespacerange";
  const map = `begincmap /CMapName /Letters def /CMapType 2 def ${ranges} ${String(pairs.length)} beginbfchar ${pairs.join(" ")} endbfchar endcmap`;
  return `/CIDInit /ProcSet findresource begin 12 dict begin ${map} end end`;
}

/** Writes `/work/<folder>/<name>`, alone in its folder. */
export function writePdf(folder: string, name: string, pages: readonly PdfPage[], look?: Look): void {
  const path = join(WORK_ROOT, folder);
  rmSync(path, { recursive: true, force: true });
  mkdirSync(path, { recursive: true });
  writeFileSync(join(path, name), pdf(pages, look));
}
