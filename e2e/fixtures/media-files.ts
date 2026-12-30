import { mkdirSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { crc32, deflateSync } from "node:zlib";
import { hideItem } from "./hide-item.ts";
import { pdf, writePdf } from "./pdf-files.ts";
import { WORK_ROOT } from "./work-root.ts";

/**
 * Files of several types for the file type icons and the image and PDF viewers (M5 L5, L7), made
 * here so the repository holds no binary fixtures: `/work/media` with three images (PNG of known
 * sizes, an SVG), a two-page PDF, an audio name, an archive, a file of no known type and a folder
 * named like an image.
 */
export function writeMediaFiles(folder: string = join(WORK_ROOT, "media")): void {
  rmSync(folder, { recursive: true, force: true });
  mkdirSync(join(folder, "album.jpg"), { recursive: true });
  writeFileSync(join(folder, "a-red.png"), png(320, 200, [220, 40, 40]));
  writeFileSync(join(folder, "b-wide.png"), png(1600, 400, [40, 120, 220]));
  writeFileSync(
    join(folder, "c-shape.svg"),
    '<svg xmlns="http://www.w3.org/2000/svg" width="120" height="80"><rect width="120" height="80" fill="green"/></svg>\n',
  );
  writeFileSync(
    join(folder, "guide.pdf"),
    pdf([{ lines: ["fdash PDF page one"] }, { lines: ["fdash PDF page two"] }]),
  );
  writeFileSync(join(folder, "song.mp3"), "not really audio");
  writeFileSync(join(folder, "backup.tar.gz"), "not really an archive");
  writeFileSync(join(folder, "data.bin"), Buffer.from([0, 1, 2, 3]));
}

/**
 * Files whose type only their content tells (ADR-0034 content probe), in `/work/probe`: a `.ts`
 * that is TypeScript, one that is an MPEG transport stream (sync bytes every 188 bytes), a text
 * file and a binary file without an extension, and a PNG named `.txt` (a wrong extension).
 */
export function writeProbeFiles(): void {
  const folder = join(WORK_ROOT, "probe");
  rmSync(folder, { recursive: true, force: true });
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, "app.ts"), 'export const greeting = "hello";\n');
  const stream = Buffer.alloc(188 * 4);
  for (let packet = 0; packet < 4; packet += 1) stream[packet * 188] = 0x47;
  writeFileSync(join(folder, "clip.ts"), stream);
  writeFileSync(join(folder, "README"), "Read me first.\n");
  writeFileSync(join(folder, "blob"), Buffer.from([0, 159, 146, 150, 0, 1, 2, 3]));
  writeFileSync(join(folder, "photo.txt"), png(40, 30, [40, 160, 60]));
  writeFileSync(join(folder, "photo.pdf"), png(50, 20, [40, 60, 160]));
}

/** `/work/odd-images`: a GIF of two frames, an SVG that names no size, and a broken GIF. */
export function writeOddImages(): void {
  const folder = join(WORK_ROOT, "odd-images");
  rmSync(folder, { recursive: true, force: true });
  mkdirSync(folder, { recursive: true });
  const header = "474946383961" + "02000200800000ff00000000ff" + "21ff0b4e45545343415045322e300301000000";
  const frame = "21f904000a000000" + "2c00000000020002000002" + "0344025900";
  const moving = Buffer.from(`${header}${frame}${frame}3b`, "hex");
  writeFileSync(join(folder, "a-moving.gif"), moving);
  writeFileSync(
    join(folder, "b-no-size.svg"),
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20"><rect width="40" height="20" fill="green"/></svg>\n',
  );
  writeFileSync(join(folder, "c-broken.gif"), moving.subarray(0, 13));
}

/** Sixty images in `/work/many` (`100.png` to `159.png`): more rows than a panel shows. */
export function writeManyImages(): void {
  const folder = join(WORK_ROOT, "many");
  rmSync(folder, { recursive: true, force: true });
  mkdirSync(folder, { recursive: true });
  for (let n = 100; n < 160; n += 1) writeFileSync(join(folder, `${n}.png`), png(40, 30, [n, 160, 60]));
}

/**
 * Images in `/work/order` whose order by name, by size and by date all differ: `a.png`, `b.png`, `c.png` and the hidden
 * `.d.png`. By size (smallest first) they are b, d, a, c; by date (oldest first) c, a, d, b.
 */
export function writeOrderedImages(): void {
  const folder = join(WORK_ROOT, "order");
  rmSync(folder, { recursive: true, force: true });
  mkdirSync(folder, { recursive: true });
  const images = [
    { name: "a.png", padding: 3000, day: 2 },
    { name: "b.png", padding: 1000, day: 4 },
    { name: "c.png", padding: 4000, day: 1 },
    { name: ".d.png", padding: 2000, day: 3 },
  ];
  for (const { name, padding, day } of images) {
    const path = join(folder, name);
    // Decoders stop at the end of the picture.
    writeFileSync(path, Buffer.concat([png(40, 30, [40, 160, 60]), Buffer.alloc(padding)]));
    const time = new Date(2024, 0, day);
    utimesSync(path, time, time);
    if (name.startsWith(".")) hideItem(path);
  }
}

/** Photos for the image viewer's renditions (ADR-0034, viewer use): their own size, in pixels. */
export const PHOTO_SIZE = { width: 2600, height: 1000 } as const;

/**
 * Three photo-sized pictures in `/work/photos` (`p1.png` to `p3.png`), larger than the largest
 * rendition (2048) in pixels and in bytes (about 2 MB each, past what a rendition would weigh), so
 * the viewer shows renditions first and loads an original only when zoom needs it.
 */
export function writePhotoFiles(): void {
  const folder = join(WORK_ROOT, "photos");
  rmSync(folder, { recursive: true, force: true });
  mkdirSync(folder, { recursive: true });
  for (const [index, name] of ["p1.png", "p2.png", "p3.png"].entries()) {
    writeFileSync(join(folder, name), noisyPng(PHOTO_SIZE.width, PHOTO_SIZE.height, index + 1));
  }
}

/** `count` different photos of 1200 by 800 pixels in `folder` (`tooling/startup/compare-desktop.mjs`). */
export function writePhotos(folder: string, count: number): void {
  mkdirSync(folder, { recursive: true });
  for (let n = 1; n <= count; n += 1) writeFileSync(join(folder, `photo-${n}.png`), noisyPng(1200, 800, n));
}

/**
 * A PNG that compresses like a photo, not like a flat colour: a gradient with every fourth row of
 * pseudo-random pixels (a fixed seed, so every run writes the same bytes).
 */
function noisyPng(width: number, height: number, seed: number): Buffer {
  let state = Math.imul(seed, 2_654_435_761) >>> 0;
  const random = () => {
    // 32-bit arithmetic: a product of doubles past 2^53 loses its low bits and the noise repeats,
    // so the file compressed to about 70 KB, less than a rendition, instead of about 2 MB.
    state = (Math.imul(state, 1_103_515_245) + 12_345) >>> 0;
    return state >>> 24;
  };
  const rows: Buffer[] = [];
  for (let y = 0; y < height; y += 1) {
    const row = Buffer.alloc(1 + width * 3);
    for (let x = 0; x < width; x += 1) {
      const shade = Math.round((x / width) * 200 + (y / height) * 55);
      const pixel = y % 4 === 0 ? [random(), random(), random()] : [shade, 255 - shade, (seed * 60) % 256];
      row.set(pixel, 1 + x * 3);
    }
    rows.push(row);
  }
  return pngOf(width, height, Buffer.concat(rows));
}

/** A PNG of one colour (8-bit RGB), written without an image library. */
function png(width: number, height: number, [r, g, b]: readonly [number, number, number]): Buffer {
  const row = Buffer.alloc(1 + width * 3);
  for (let x = 0; x < width; x += 1) row.set([r, g, b], 1 + x * 3);
  return pngOf(width, height, Buffer.concat(Array.from({ length: height }, () => row)));
}

/** A PNG of 8-bit RGB rows, each led by its filter byte. */
function pngOf(width: number, height: number, pixels: Buffer): Buffer {
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(pixels)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

function chunk(type: string, data: Buffer): Buffer {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, "latin1"), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, crc]);
}

/** A PDF of ten pages that differ in height, the first the lowest, in `/work/mixed`. */
export function writeMixedPdf(): void {
  const heights = [200, 595, 900, 595, 1200, 595, 900, 595, 700, 300];
  writePdf(
    "mixed",
    "mixed.pdf",
    heights.map((height) => ({ lines: [`A page ${String(height)} high`], height })),
  );
}
