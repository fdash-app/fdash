/** Invented files for a look at the native app: a data folder of its own, a home and a root folder with a few of each kind. */
import { cp, mkdir, rm, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const PLUGIN = join(dirname(fileURLToPath(import.meta.url)), "trial-plugin");
const PAGES = 40;
/** Two pictures of 8 x 8 pixels, red and blue. */
const GIF =
  "R0lGODlhCAAIAJEAAP8AAAAA/wAAAAAAACH/C05FVFNDQVBFMi4wAwEAAAAh+QQEMgAAACwAAAAACAAIAAACJQQIECBAgAABAgQIECBAgAABAgQIECBAgAABAgQIECBAgAABAgUAIfkEBDIAAAAsAAAAAAgACAAAAiVMmDBhwoQJEyZMmDBhwoQJEyZMmDBhwoQJEyZMmDBhwoQJEyYFADs=";
const SVG = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 300"><rect width="400" height="300" fill="#2a7"/><circle cx="200" cy="150" r="90" fill="#fc3"/></svg>`;

/** A PDF of plain text: enough pages to scroll. */
function pdf() {
  const objects = [
    "<< /Type /Catalog /Pages 2 0 R >>",
    "",
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
  ];
  const kids = [];
  for (let page = 1; page <= PAGES; page += 1) {
    const lines = Array.from(
      { length: 35 },
      (_, line) => `0 -18 Td (Paragraph ${String(line + 1)}: nothing in this document is real.) Tj`,
    );
    const title = `(Invented report, page ${String(page)} of ${String(PAGES)}) Tj`;
    const text = `BT /F1 28 Tf 72 720 Td ${title} /F1 12 Tf ${lines.join(" ")} ET`;
    const number = objects.length + 1;
    kids.push(`${String(number)} 0 R`);
    objects.push(
      `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> /Contents ${String(number + 1)} 0 R >>`,
      `<< /Length ${String(text.length)} >>\nstream\n${text}\nendstream`,
    );
  }
  objects[1] = `<< /Type /Pages /Kids [${kids.join(" ")}] /Count ${String(PAGES)} >>`;
  let file = "%PDF-1.4\n";
  const places = objects.map((object, index) => {
    const at = file.length;
    file += `${String(index + 1)} 0 obj\n${object}\nendobj\n`;
    return `${String(at).padStart(10, "0")} 00000 n \n`;
  });
  const size = String(objects.length + 1);
  return `${file}xref\n0 ${size}\n0000000000 65535 f \n${places.join("")}trailer\n<< /Size ${size} /Root 1 0 R >>\nstartxref\n${String(file.length)}\n%%EOF\n`;
}

/** Makes `folder` anew: `native` (the data of the app), `home` and `files`, the only root. */
export async function makeTrialFolder(folder) {
  await rm(folder, { recursive: true, force: true });
  const files = join(folder, "files");
  await mkdir(files, { recursive: true });
  await mkdir(join(folder, "home"));
  await mkdir(join(folder, "native/plugins"), { recursive: true });
  // Its command in the app menu opens a page that keeps data of its own.
  await cp(PLUGIN, join(folder, "native/plugins/trial-page/1.0.0"), { recursive: true });
  await writeFile(join(files, "Report.pdf"), pdf(), "latin1");
  await writeFile(join(files, "Blink.gif"), Buffer.from(GIF, "base64"));
  await writeFile(join(files, "Drawing.svg"), SVG);
  const lines = Array.from({ length: 2000 }, (_, line) => `Line ${String(line + 1)} of an invented text.`);
  await writeFile(join(files, "Notes.txt"), lines.join("\n"));
  await writeFile(
    join(folder, "native/fdash.toml"),
    `[[roots]]\nid = "files"\nlabel = "Files"\npath = ${JSON.stringify(files)}\n[desktop]\ndrives = false\n`,
  );
}
