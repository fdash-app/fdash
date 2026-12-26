/** The icons ui-kit draws, as SVG files: the names from its table, the shapes from lucide (ISC). */
import { createRequire } from "node:module";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

/** The type icons of rows (`file-type-icon.tsx`), which have no name in ui-kit's table. */
const ROW_ICONS = { "row-root": "HardDrive", "row-parent": "CornerLeftUp", "row-folder": "Folder" };
const FILE_ICONS = { "row-symlink": "FileSymlink", "row-file": "File", "row-other": "FileQuestion" };

export async function iconFiles(source, uiKit) {
  const require = createRequire(join(uiKit, "package.json"));
  // The versions ui-kit has, so that nothing else depends on them.
  const load = (name) => import(pathToFileURL(require.resolve(name)).href);
  const lucide = await load("lucide-react");
  const { createElement } = await load("react");
  const { renderToStaticMarkup } = await load("react-dom/server");
  const table = source.slice(source.indexOf("const ICONS = {"), source.indexOf("} as const"));
  const named = [...table.matchAll(/^ {2}(\w+): (\w+),$/gm)].map(([, name, icon]) => [name, icon]);
  const all = [...named, ...Object.entries(ROW_ICONS), ...Object.entries(FILE_ICONS)];
  const shape = (icon) => {
    const markup = renderToStaticMarkup(createElement(lucide[icon]));
    return markup.slice(markup.indexOf(">") + 1, markup.lastIndexOf("</svg>"));
  };
  // A toolkit draws an icon in one colour, so the light inside of a folder is an icon of its own.
  const inside = ["icons/row-folder-fill.svg", wrap(shape("Folder"), 'fill="#000" stroke="none"')];
  // Rows have thinner lines, as in `file-type-icon.tsx`.
  const style = (name) => (name.startsWith("row-") ? OUTLINE.replace('width="2"', 'width="1.5"') : OUTLINE);
  const outlines = all.map(([name, icon]) => [`icons/${name}.svg`, wrap(shape(icon), style(name))]);
  return [...outlines, inside];
}

const OUTLINE = 'fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"';

const wrap = (inner, style) =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" ${style}>${inner}</svg>\n`;
