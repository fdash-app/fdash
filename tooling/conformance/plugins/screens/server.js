// A screen that shows what it was opened with and every message it got. A press on `crash` ends the process, on `fail` the
// screen, on `hang` it takes nothing any more, and on `end` it is over. A change of `save` saves settings, its value as JSON,
// of `read` reads the file of that name in `media`, and of `watch` waits once for a change of those in a JSON list.

const at = (name) => ({ rootId: "media", mounts: [], segments: [{ tag: "text", val: name }] });
const nameOf = (path) => path.segments[0].val;

/** The size that `stat` tells, the second and third byte, and the encoding and all of the text. */
async function readParts(host, call, path) {
  const { size } = await host.files.stat(call, path);
  const file = { tag: "path", val: path };
  const text = await readToEnd(host, await host.files.readFile(call, file, 1, 2));
  const { encoding, utf8 } = await host.files.readText(call, file);
  return { size, text, encoding, all: await readToEnd(host, utf8) };
}

async function readToEnd(host, stream) {
  const pieces = [];
  for (;;) {
    const piece = await host.bytes.read(stream, 65_536);
    if (piece.length === 0) return Buffer.concat(pieces).toString("utf8");
    pieces.push(piece);
  }
}

// biome-ignore lint/style/noDefaultExport: the plugin host loads the default export.
export default {
  create: (host) => ({
    lifecycle: {
      hello: () => ({ apiVersion: "0.7.2", requires: [], uses: ["screens"] }),
      activate: () => undefined,
      deactivate: () => undefined,
    },
    screens: {
      async run(call, { screenId, opening }) {
        let version = 0;
        const show = (id, said, answers) => {
          version += 1;
          const element = { type: "text", id, text: JSON.stringify(said) };
          host.screen.update(call.id, { version, answers, elements: [element] });
        };
        // Nothing comes before something was said.
        const none = await host.screen.next(call.id, 10);
        show("opened", { screenId, opening, none }, 0);
        for (;;) {
          const messages = await host.screen.next(call.id);
          for (const message of messages) {
            show("said", message, message.n);
            if (message.type === "change" && message.id === "save") {
              const saved = host.settings.set(call.id, JSON.parse(message.value));
              const refused = ({ code, message: why }) => ({ refused: code, message: why });
              show("settings", await saved.catch(refused), message.n);
            }
            if (message.type === "change" && message.id === "read") {
              const read = readParts(host, call.id, at(message.value));
              show("read", await read.catch(({ code }) => ({ refused: code })), message.n);
            }
            if (message.type === "change" && message.id === "watch") {
              const changes = await host.files.changes(call.id, JSON.parse(message.value).map(at));
              const now = changes.map(({ path, entry, problem }) => [
                nameOf(path),
                problem?.code ?? entry.size,
              ]);
              show("changes", Object.fromEntries(now), message.n);
            }
            if (message.type !== "press") continue;
            if (message.id === "crash") process.exit(3);
            if (message.id === "fail") throw Object.assign(new Error("No more"), { code: "notFound" });
            if (message.id === "hang") await new Promise(() => undefined);
            if (message.id === "end") return;
          }
        }
      },
    },
  }),
};
