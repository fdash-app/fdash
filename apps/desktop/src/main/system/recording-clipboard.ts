import type { OfferedFiles } from "./offered-files.ts";
import type { ClipboardFiles, SystemClipboard } from "./system-clipboard.ts";

/** What a program that pastes offered files would get, each file read as text; `null`: they cannot be given. */
async function pasted(files: OfferedFiles): Promise<object[] | null> {
  const items = await files.list();
  if (items === undefined) return null;
  const found: object[] = [];
  for (const [at, { segments, folder }] of items.entries()) {
    const content = folder ? undefined : await files.open(at, 0, new AbortController().signal);
    const text = content === undefined ? {} : { text: await new Response(content).text() };
    found.push({ name: segments.join("/"), folder, ...text });
  }
  return found;
}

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
    // As if it were pasted at once, so that a test sees what a program would get.
    async offer(own, files) {
      held = { mode: "copy", paths: [], record: own };
      token += 1;
      await record({ how: "clipboard.offer", record: own, files: await pasted(files) });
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
