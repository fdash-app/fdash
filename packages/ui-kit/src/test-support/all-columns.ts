import type { ShownColumn } from "../file-list.tsx";

/** Every column of a list with `extra` further ones, at any width. */
export function allColumns(extra = 0): () => readonly ShownColumn[] {
  const columns: readonly ShownColumn[] = [
    { id: "ext", widthInRem: 4 },
    { id: "size", widthInRem: 6 },
    { id: "mtime", widthInRem: 10 },
    ...Array.from({ length: extra }, () => ({ id: "extra", widthInRem: 7 }) as const),
  ];
  return () => columns;
}
