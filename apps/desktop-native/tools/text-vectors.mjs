/** What the sources of the text viewer plugin answer for chosen files, for the tests of the native text viewer. */

const VIEWER = "plugins/text-viewer/src";

const bytesOf = (text) => [...new TextEncoder().encode(text)];

function utf16(text, isLittle) {
  const units = Array.from({ length: text.length }, (_, at) => text.charCodeAt(at));
  return units.flatMap((unit) => (isLittle ? [unit & 255, unit >> 8] : [unit >> 8, unit & 255]));
}

const CZECH = "Příliš žluťoučký kůň 😀 úpěl\r\n";
const LONG = "dlouhý řádek bez konce, ";

/** Written as a beginning and a part that repeats, so that large files stay small here. */
const FILES = [
  { name: "empty", start: [], unit: [], times: 0 },
  { name: "ascii", start: [], unit: bytesOf("one line of it\n"), times: 9000 },
  { name: "utf-8", start: [], unit: bytesOf(CZECH), times: 6000 },
  { name: "utf-8 with a mark", start: [0xef, 0xbb, 0xbf], unit: bytesOf(CZECH), times: 3 },
  { name: "one long line", start: [], unit: bytesOf(LONG), times: 9000 },
  { name: "utf-16le", start: [0xff, 0xfe], unit: utf16(CZECH, true), times: 4000 },
  { name: "utf-16be", start: [0xfe, 0xff], unit: utf16(LONG, false), times: 4000 },
  { name: "windows-1252", start: [], unit: [...bytesOf("caf"), 0xe9, 0x20, 0x80, 0x0a], times: 500 },
  { name: "binary", start: [0x7f, 0x45, 0x4c, 0x46], unit: [0, 1, 0x0a, 0xff, 0x41, 9, 0x7f], times: 20_000 },
  { name: "ascii, then utf-8", start: bytesOf("a\n".repeat(2000)), unit: bytesOf("é\n"), times: 800_000 },
  { name: "ascii, then others", start: bytesOf("a\n".repeat(2000)), unit: [0xe9, 0x0a], times: 1_200_000 },
  { name: "many short lines", start: [], unit: [0x0a], times: 30_000 },
];
/** Places in a file, as parts of its size. */
const PLACES = [0, 0.1, 0.33333, 0.5, 0.75, 0.99, 1];

function whole({ start, unit, times }) {
  const bytes = new Uint8Array(start.length + unit.length * times);
  bytes.set(start);
  for (let at = start.length; at < bytes.length; at += unit.length) bytes.set(unit, at);
  return bytes;
}

async function textOf(viewer, spec) {
  const bytes = whole(spec);
  const read = async (from, to) => ({ bytes: bytes.slice(from, to), size: bytes.length, version: "1" });
  const line = ({ from, to, startsLine, text }) => ({
    from,
    to,
    startsLine,
    text: text.replace(/\n$/, "").slice(0, 60),
  });
  const block = (found) =>
    found === undefined
      ? null
      : {
          from: found.from,
          to: found.to,
          isOpen: found.isOpen,
          count: found.lines.length,
          first: line(found.lines[0]),
          last: line(found.lines.at(-1)),
        };
  const places = [];
  for (const part of PLACES) {
    const file = new viewer.TextFile(new viewer.FileBytes(read));
    const at = Math.floor(bytes.length * part);
    await file.open(at);
    const { encoding, isBinary, isSmall, start } = file;
    const edge = await file.edgeAt(at);
    const after = await file.blockAfter(edge);
    const before = await file.blockBefore(edge.at);
    const opened = { encoding, isBinary, isSmall, start };
    places.push({ at, opened, edge, after: block(after), before: block(before) });
  }
  return { ...spec, places };
}

const SEEN = [
  [0, 0, 0, 0],
  [0, 100, 0, 1000],
  [900, 1000, 0, 1000],
  [3, 50, 3, 5_000_000_000],
  [2_500_000_000, 2_500_004_000, 3, 5_000_000_000],
];
const TYPED = ["", "1", "0", "1 234", "1,234.5", "12'000", "x", "-3", "0012", "1234567890123456", "\u00a07"];

export async function textVectors(load) {
  const from = (name) => load(`${VIEWER}/${name}.ts`);
  const viewer = { ...(await from("text-file")), ...(await from("file-bytes")) };
  const { positionOf, targetOf } = await from("text-bar");
  const { typedLine } = await from("go-to-line");
  const files = [];
  for (const spec of FILES) files.push(await textOf(viewer, spec));
  return {
    files,
    positions: SEEN.map(([top, bottom, start, end]) => {
      const position = positionOf({ top, bottom, start, end });
      return { top, bottom, start, end, position, target: targetOf(position, { start, end }) };
    }),
    typed: TYPED.map((text) => [text, typedLine(text) ?? null]),
  };
}
