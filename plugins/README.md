# Built-in plugins

Built-in plugins live here, one folder per plugin, and use exactly the same package format and SDK as
external plugins (brief section 8.3). They may import `@fdash-app/plugin-sdk` only.

| Folder         | What it contributes                                                                          |
| -------------- | -------------------------------------------------------------------------------------------- |
| `archive-zip`  | Zip archives opened as folders, unpack, pack and folder downloads (VFS provider, operations) |
| `checksum`     | SHA-256 checksums of the selected files as a report (a command and a task)                   |
| `renditions`   | Thumbnails and previews of JPEG, PNG and WebP images                                         |
| `file-types`   | The default file types and their icons (declarative only, no code)                           |
| `text-editor`  | The editor of text files up to 256 KiB, a described screen, and "New text file" (ADR-0061)   |
| `text-viewer`  | The viewer of text files of any size, a described screen (ADR-0060)                          |
| `image-viewer` | The image viewer (a page)                                                                    |
| `pdf-viewer`   | The PDF viewer with pdf.js (a page)                                                          |

The others are built with Vite like every plugin (ADR-0035, `docs/plugins.md`): pages from `ui/` into `dist/ui/`; the
image ships the folders, not packages.

`text-viewer/parts` is a crate of its own: the find and line rows that `text-viewer` and `text-editor` share.

`archive-zip`, `checksum`, `renditions`, `text-editor` and `text-viewer` are written in Rust (ADR-0042) with `packages/fdash-plugin-sdk` and built into the WebAssembly components
`dist/server.wasm` by `tooling/rust-plugins/build-plugins.mjs`, which `pnpm build` calls. That needs Rust with the target
`wasm32-unknown-unknown`, and clang 16 or newer for `renditions` (docs/testing.md "Plugins in Rust"). `Cargo.toml` here is the workspace of these plugins, with the versions of their crates;
`pnpm test:rust-plugins` checks and tests them.
