import type { ClipboardFiles, SystemClipboard } from "./system-clipboard.ts";

/**
 * A clipboard of the app's own that writes down what it is asked: for the tests of the desktop app, so that none ever
 * touches the clipboard of who runs them. `append` adds one line to the record; the files stay here. `other` gives
 * what another program has copied meanwhile, which replaces them as in a real clipboard.
 */
export function recordingClipboard(
  append: (line: string) => Promise<void>,
  other: () => Promise<ClipboardFiles | undefined> = () => Promise.resolve(undefined),
): SystemClipboard {
  let held: ClipboardFiles = { mode: "copy", paths: [] };
  let token = 0;
  const record = (line: object) => append(`${JSON.stringify(line)}\n`);
  return {
    async write(files) {
      held = files;
      token += 1;
      await record({ how: "clipboard.write", ...files });
      return undefined;
    },
    async read() {
      const taken = await other();
      if (taken !== undefined) {
        held = taken;
        token += 1;
      }
      await record({ how: "clipboard.read" });
      return { ok: true, files: held, token };
    },
    async clear(asked) {
      await record({ how: "clipboard.clear", cleared: asked === token });
      if (asked !== token) return undefined;
      held = { mode: "copy", paths: [] };
      token += 1;
      return undefined;
    },
    dispose: () => undefined,
  };
}
