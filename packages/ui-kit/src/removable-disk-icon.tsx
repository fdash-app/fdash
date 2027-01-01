import { createLucideIcon } from "lucide-react";

/**
 * A USB stick lying flat, drawn as the drive beside it is (`HardDrive`): the same grid and stroke, a body that takes
 * the same pale fill, and the narrower plug with its two contacts. Lucide's USB sign is a thin scribble at list size.
 */
export const RemovableDiskIcon = createLucideIcon("removable-disk", [
  ["rect", { x: "2", y: "6", width: "13", height: "12", rx: "2", key: "body" }],
  ["path", { d: "M15 8.5h6a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1h-6", key: "plug" }],
  ["path", { d: "M18 10.75h.5", key: "contact-one" }],
  ["path", { d: "M18 13.25h.5", key: "contact-two" }],
  ["path", { d: "M6 12h.01", key: "light" }],
]);
