import { z } from "zod";
import { FileTimeSchema, RootIdSchema, VfsPathSchema } from "./common.ts";

/**
 * Which names a root can store (G45): `posix` refuses only `/`; `windows` also `< > : " \\ | ? *`,
 * control characters, device names (`CON`, `LPT1`, ...) and a trailing dot or space.
 * `maxLength` counts UTF-8 bytes on `posix`, UTF-16 code units on `windows`.
 */
export const NameRulesSchema = z.object({
  charset: z.enum(["posix", "windows"]),
  requiresUtf8: z.boolean(),
  maxLength: z.int().positive(),
});

export const RootCapabilitiesSchema = z.object({
  writable: z.boolean(),
  caseSensitive: z.boolean(),
  supportsSymlinks: z.boolean(),
  supportsPosixPermissions: z.boolean(),
  /** API 5.6.0. Absent: the root stores every valid name (a mount). */
  nameRules: NameRulesSchema.optional(),
});

/**
 * A configured root or a mount (an archive opened as a folder). `path` is its root directory:
 * `path.mount` is set for a mount, and `path.mount.source` chains outwards, so the client builds
 * breadcrumbs through the source files without parsing text.
 */
export const RootSchema = z.object({
  path: VfsPathSchema,
  label: z.string(),
  /**
   * The name the owner of a drive gave its volume (the desktop app): it describes the root and is never part
   * of its label. Absent: none.
   */
  volumeName: z.string().min(1).optional(),
  /**
   * API 8.0.0. Of a disk: `removable` is one that is taken out (a USB stick or disk, a card), and its root id is
   * made from the identity of its file system. Absent: no disk (a folder of the storage, a mount).
   */
  kind: z.enum(["disk", "removable"]).optional(),
  capabilities: RootCapabilitiesSchema,
});

/**
 * API 7.2.0. A core that runs on Windows says so with this: `drives` are the roots that have a drive letter, also
 * drives that are not there now. A path on one is written `C:\\Users`, any other with `\\` for `/`.
 */
export const WindowsPathsSchema = z.object({
  drives: z.array(z.object({ letter: z.string().regex(/^[A-Z]$/), rootId: RootIdSchema })),
});

export type WindowsPathsDto = z.infer<typeof WindowsPathsSchema>;

/** What a symlink leads to, with every link on the way followed: a link is never what is at the end. */
export const LinkTargetKindSchema = z.enum(["file", "directory", "other"]);

export const EntrySchema = z.object({
  path: VfsPathSchema,
  /**
   * The name for display: Unicode as is, bytes that are not valid UTF-8 as `\xNN`. Never parse it;
   * the name itself is the last segment of `path`.
   */
  displayName: z.string().min(1),
  kind: z.enum(["file", "directory", "symlink", "other"]),
  size: z.int().nonnegative().optional(),
  mtimeMs: FileTimeSchema,
  mode: z.int().nonnegative().optional(),
  isHidden: z.boolean(),
  /**
   * Of a symlink: what is there, also without a `target`, and where it is, when that lies in a root of the storage.
   * Neither for one that leads nowhere. On Windows the link itself says them and the target is not looked at.
   */
  symlink: z
    .object({ target: VfsPathSchema.optional(), targetKind: LinkTargetKindSchema.optional() })
    .optional(),
  /**
   * Of a file that is a shortcut of Windows (`.lnk`) to a folder of the storage: that folder. The shortcut alone is read,
   * so the folder may be gone. The entry stays the file it is.
   */
  shortcut: VfsPathSchema.optional(),
  /** Direct children of a directory (hidden ones included); absent when the server did not count. */
  childCount: z.int().nonnegative().optional(),
});

/**
 * One page of a directory listing: `{ entries, complete, cursor? }`. v1 always returns everything
 * with `complete: true`; clients already request the next page with `cursor` while `complete` is
 * false, so paged listings of huge folders need no contract change.
 */
/** Where a paged directory listing goes on; opaque to clients (v1 never sends one). */
export const ListingCursorSchema = z.string().min(1).max(4096);

export const DirectoryListingSchema = z.object({
  path: VfsPathSchema,
  entries: z.array(EntrySchema),
  complete: z.boolean(),
  cursor: ListingCursorSchema.optional(),
});

export type RootDto = z.infer<typeof RootSchema>;
export type EntryDto = z.infer<typeof EntrySchema>;
export type LinkTargetKindDto = z.infer<typeof LinkTargetKindSchema>;
export type DirectoryListingDto = z.infer<typeof DirectoryListingSchema>;
