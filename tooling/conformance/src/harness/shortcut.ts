/**
 * The bytes of a shortcut of Windows (MS-SHLLINK) that names `path` on this machine, which has to be ASCII. With
 * `folder` its header says that it is one.
 */
export function shortcutTo(path: string, kind: "folder" | "file"): Buffer {
  const header = Buffer.alloc(0x4c);
  Buffer.from("4c0000000114020000000000c000000000000046", "hex").copy(header);
  header.writeUInt32LE(0x2, 20);
  header.writeUInt32LE(kind === "folder" ? 0x10 : 0x20, 24);
  // The header of the `LinkInfo`, then the empty rest of the path and the path.
  const infoHeader = 0x1c;
  const info = Buffer.alloc(infoHeader);
  const text = Buffer.from(`\0${path}\0`, "ascii");
  [info.length + text.length, infoHeader, 1, 0, infoHeader + 1, 0, infoHeader].forEach((value, at) => {
    info.writeUInt32LE(value, 4 * at);
  });
  return Buffer.concat([header, info, text]);
}
